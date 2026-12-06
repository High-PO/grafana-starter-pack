# Alerting as code

```
crates/alerting (Rust) ──cargo run──▶ chart/files/alerting/*.json ──ConfigMap grafana_alert="1"──▶ Grafana alerts sidecar
                                      chart/files/dashboards/alert-snapshots.json ──grafana_dashboard="1"──▶ dashboards sidecar
```

Rules, contact points, the notification policy tree and message templates are plain Rust values.
They are turned into Grafana's
[file-provisioning format](https://grafana.com/docs/grafana/latest/alerting/set-up/provision-alerting-resources/file-provisioning/)
by explicit serde structs (no hidden defaults), checked, and written for the add-on chart.
Provisioned resources are read-only in the Grafana UI: change them in code.

## Layout

| Path (`crates/alerting/src/`) | Contents |
|---|---|
| `rules/node.rs`, `rules/kubernetes.rs`, `rules/monitoring.rs` | the bundled rule groups |
| `rules/promql.rs` | shared PromQL fragments |
| `model/` | `RuleSpec` (one rule), `Op`, `Severity`, `Unit` |
| `notification/` | contact points (`slack-default`, `slack-oncall`, `slack-events`), policy tree, Slack templates, HMAC settings |
| `snapshot/` | the "Alert Snapshots" dashboard and its stable panel ids |
| `provisioning/` | serde structs of the provisioning file format |
| `build/` | `RuleSpec` → provisioning rule (+ snapshot panel) |
| `check/` | whole-bundle checks: unique uids/titles, policy → contact point references, snapshot panels, forbidden `$` |
| `cli.rs`, `settings.rs`, `text.rs` | strict flags and validators |
| `output.rs` | writes files atomically into plain directories |

## Workflow

```bash
cd crates/alerting
cargo test
cargo run -p starter-alerting           # rewrites ../../chart/files/alerting and ../../chart/files/dashboards
git add -A && git commit                # CI fails if the generated files are stale
helm upgrade starter ../../chart -n monitoring -f ../../profiles/<profile>/values-starter-pack.yaml
```

Flags (each at most once; unknown flags, stray arguments and invalid values are errors):

| Flag | Default | |
|---|---|---|
| `--datasource-uid` | `prometheus` | uid of the Prometheus-compatible datasource, 1-40 of `[A-Za-z0-9_-]` |
| `--folder` | `Platform Alerts` | Grafana folder for the rule groups |
| `--node-exporter-job` | `node-exporter` | `job` label of node-exporter targets (PromQL-safe characters only) |
| `--out`, `--dashboards` | `../../chart/files/...` | output directories (must differ, must not be symlinks) |

Generation fails, and nothing is written, on:

- a rule whose uid, title, `for`, threshold, labels or annotations are malformed
- duplicate rule uids or titles, duplicate snapshot panel ids
- a policy route pointing at a contact point that does not exist
- any `$` except the HMAC secret reference (see below)

PromQL syntax is checked in CI with Prometheus' own parser:
`python3 scripts/check-promql.py chart/files/alerting > rules.yaml && promtool check rules rules.yaml`.

## Bundled rules

| Group | Rules |
|---|---|
| `node` | NodeExporterDown, NodeNotReady, NodePressure, NodeFilesystemAlmostFull (85%), NodeFilesystemFull (95%), NodeFilesystemFillingUp (24h prediction), NodeMemoryHigh (95%), NodeCPUHigh (90% for 30m) |
| `kubernetes` | PodCrashLooping, PodNotReady (Job pods excluded), Deployment/StatefulSet replicas mismatch, DaemonSetUnavailable, ContainerOOMKilled, PersistentVolumeAlmostFull, JobFailed |
| `monitoring` | MetricsDatasourceUnreachable (`vector(1)` with no-data/error → firing), TargetDown, EndpointDown (blackbox) |

They replace the alerting groups of the kube-prometheus-stack `defaultRules`, which the profiles
turn off. Thresholds are starting points: tune them to your environment.

## Adding a rule

```rust
// crates/alerting/src/rules/payments.rs
use crate::model::{Op, RuleSpec, Severity, Unit};

pub(super) fn rules() -> Vec<RuleSpec> {
    vec![
        RuleSpec::new(
            "payments-error-rate",
            "PaymentsErrorRate",
            r#"sum(rate(http_requests_total{job="payments",code=~"5.."}[5m])) / sum(rate(http_requests_total{job="payments"}[5m]))"#,
            Op::Gt,
            0.02,
            "10m",
            Severity::Critical,
            r#"payments 5xx ratio is {{ humanizePercentage (index .Values "A").Value }}"#,
        )
        .with_runbook("https://runbooks.example.com/payments/error-rate")
        .with_label("team", "payments")
        .with_unit(Unit::Ratio),
    ]
}
```

Then add `mod payments;` and `RuleGroup { name: "payments", rules: payments::rules() }` in
`rules/mod.rs`. The group becomes `rules-payments.json` and its own ConfigMap.

- The PromQL returns a **value**; the threshold expression compares it. Every series becomes its
  own alert instance, and `(index .Values "A").Value` is the value in templates.
- `uid` is unique, at most 40 characters of `[A-Za-z0-9_-]`, and also derives the snapshot panel
  id (`crc32(uid) % 900000 + 100`), so renaming a uid changes the panel.
- `.alert_on_no_data()` when a disappearing series is itself the incident.
- `.without_snapshot()` for event-style alerts where a graph adds nothing.
- Runbook URLs must be `https://`. Label names must be valid and not `severity`, `alertname` or
  `grafana_folder`.

## Routing to teams

Add a contact point in `notification/contact_points.rs` and a route in `notification/policy.rs`
(routes are evaluated in order; the first match wins):

```rust
webhook("slack-payments", "payments", Templates::State),   // contact_points()

Route {                                                    // policy().routes, before the severity route
    receiver: "slack-payments".to_owned(),
    object_matchers: vec![Matcher("team", "=", "payments")],
    group_wait: None,
    repeat_interval: "4h",
},
```

Then add `payments` to `slackRelay.channels` and a `channel-payments` key to the relay Secret.

## How the pieces fit

- **Signed webhooks.** Every contact point carries
  `hmacConfig: {secret: "$SLACK_RELAY_HMAC_SECRET", header: X-Grafana-Alerting-Signature, timestampHeader: X-Grafana-Alerting-Timestamp}`.
  Grafana replaces `$SLACK_RELAY_HMAC_SECRET` from its own environment when it loads the file, so
  the key is never in Git or in a ConfigMap, and signs each webhook with HMAC-SHA256 over
  `"<timestamp>:<body>"`. The relay rejects anything unsigned, stale, tampered or replayed.
- **`maxAlerts: 50`** bounds the payload; Grafana reports the rest in `truncatedAlerts`.
- **`$` in provisioning files.** Grafana expands `$NAME` / `${NAME}` in provisioning files as
  environment variables, so `{{ $labels.instance }}` silently turns into `{{ .instance }}`. Use
  `{{ .Labels.instance }}` and `{{ (index .Values "A").Value }}`. Generation fails on any other `$`.
- **One notifications file.** The sidecar reloads ConfigMaps one at a time; a policy that references
  a contact point that is not loaded yet fails with `Invalid format of the submitted route`.
  Contact points, policy and templates are therefore one file (`notifications.json`).
- **Stale files.** Generation deletes the output directory's `*.json` first (regular files only), so
  a removed group does not keep being provisioned.
- **Snapshots of the right target.** Rendering an existing dashboard uses its default variable values
  (one node, one namespace). The snapshot dashboard plots the rule's own query for every series with
  the threshold line, so the picture shows which series crossed it.
- **Namespace-independent files.** The contact point URL contains `__SLACK_RELAY_URL__`, which the
  chart replaces with the relay's in-cluster URL.
- **No Slack markup in templates.** The relay escapes all text (so a label value cannot inject
  `<!channel>` or a link); URLs such as runbooks are printed plainly and Slack links them itself.
