# grafana-starter-pack

**English** | [한국어](README.ko.md)

An opinionated starting point for running Grafana on Kubernetes the way a company would: highly
available, SSO-only, secrets out of Git, every alert rule in code, and Slack alerts that carry the
graph of what is wrong.

- **Three install profiles** for the common ways Grafana is deployed: kube-prometheus-stack with
  its bundled Grafana, kube-prometheus-stack plus a separately managed Grafana, or a standalone
  Grafana in front of Mimir / Thanos / any Prometheus-compatible backend.
- **An enterprise Grafana baseline** shared by all profiles: 2 replicas on PostgreSQL, clustered
  unified alerting, OIDC with group → role mapping, security headers, Ingress with TLS,
  NetworkPolicies, image renderer, sidecar provisioning.
- **Alerting as code** in Rust: node, workload and monitoring rules, routing and templates,
  checked at generation time and written as Grafana provisioning files.
- **A Slack relay** (Rust) that posts each alert as one Grafana-style message with the rendered
  graph inside it, instead of Grafana's text message plus a thread reply. Webhooks are
  HMAC-signed by Grafana and verified before anything is parsed; see [docs/security.md](docs/security.md).

```
                ┌──────────────── profiles/ (values for the upstream charts) ────────────────┐
                │  A: kube-prometheus-stack + bundled Grafana                                 │
                │  B: kube-prometheus-stack (grafana.enabled=false) + grafana-community chart │
                │  C: grafana-community chart + external Mimir / Thanos / Prometheus          │
                └─────────────────────────────────────────────────────────────────────────────┘
                                                  │
 crates/alerting (Rust) ─cargo run─▶ chart/ (add-on chart, same namespace as Grafana)
                                             ├─ ConfigMaps grafana_alert="1"   → rules, contact points, policy, templates
                                             ├─ ConfigMap  grafana_dashboard="1" → "Alert Snapshots" dashboard
                                             └─ slack-relay (Rust) ── renders panels ── posts to Slack
```

## Choose a profile

| | A. KPS bundled | B. KPS + separate Grafana | C. Standalone |
|---|---|---|---|
| You have | nothing yet, one cluster | KPS, but want Grafana's lifecycle separate | a metrics backend already (Mimir, Thanos, AMP, ...) |
| Charts | kube-prometheus-stack | kube-prometheus-stack + grafana | grafana |
| Dashboards / datasource | from KPS | from KPS (`forceDeploy*`) | your own |

Details and trade-offs: [docs/profiles.md](docs/profiles.md).

## Quick start (profile B)

```bash
kubectl create namespace monitoring
# 1. Secrets grafana-admin and grafana-env (examples/secrets.example.yaml) and a PostgreSQL database
# 2. Replace the example.com / example.internal placeholders in profiles/b-kps-separate-grafana/

helm upgrade --install kps oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack \
  --version 94.5.0 -n monitoring -f profiles/b-kps-separate-grafana/values-kube-prometheus-stack.yaml
helm upgrade --install grafana oci://ghcr.io/grafana-community/helm-charts/grafana \
  --version 14.7.1 -n monitoring -f profiles/b-kps-separate-grafana/values-grafana.yaml

# 3. Slack app, Grafana Viewer service account token, one HMAC key (in grafana-env as
#    SLACK_RELAY_HMAC_SECRET and in the relay Secret as hmac-secret), Secret grafana-slack-relay
#    (docs/slack-relay.md)
helm upgrade --install starter ./chart -n monitoring \
  -f profiles/b-kps-separate-grafana/values-starter-pack.yaml
```

## Compatibility

| | |
|---|---|
| Kubernetes | 1.25+ (CI e2e on 1.34 and 1.37) |
| cgroup | v2 and v1 (v1 needs Kubernetes ≤ 1.34 or kubelet `failCgroupV1: false`; the starter-pack components themselves do not read cgroups) |
| CPU | amd64, arm64 |
| Grafana | 13.x (webhook signing needs 12+) |

Details: [docs/compatibility.md](docs/compatibility.md).

## Repository layout

| Path | |
|---|---|
| [`profiles/`](profiles) | values for kube-prometheus-stack 94.5.0 and grafana 14.7.1, one folder per profile |
| [`chart/`](chart) | add-on Helm chart: alerting ConfigMaps, snapshot dashboard, Slack relay, HA gossip NetworkPolicy |
| [`crates/alerting/`](crates/alerting) | Rust generator for rules, contact points, policy and templates |
| [`crates/slack-relay/`](crates/slack-relay) | the relay (Rust, HTTP/1.1, rustls with post-quantum key exchange, 7 MB distroless image) |
| [`examples/secrets.example.yaml`](examples/secrets.example.yaml) | every Secret and key the profiles expect (placeholders) |
| [`docs/`](docs) | [profiles](docs/profiles.md) · [enterprise baseline](docs/enterprise.md) · [alerting as code](docs/alerting.md) · [Slack relay](docs/slack-relay.md) · [security design](docs/security.md) · [compatibility](docs/compatibility.md) |

## What "enterprise" means here

| | |
|---|---|
| Availability | 2 replicas, PDB, anti-affinity, shared PostgreSQL, clustered alerting (gossip on 9094) |
| Identity | OIDC SSO, IdP groups → Admin / Editor / Viewer, no sign-up, no anonymous access |
| Secrets | only `existingSecret` / `envFromSecrets`; the chart refuses secrets in `grafana.ini` |
| Network | TLS Ingress (or Gateway API), NetworkPolicies for Grafana, renderer and relay |
| Alerting | one alerting brain (Grafana), rules reviewed as code, recording rules kept for dashboards, signed webhooks |
| Operations | pinned chart and image versions, JSON logs, ServiceMonitor, CI that renders every profile |

See [docs/enterprise.md](docs/enterprise.md) for each setting and what to adapt.

## Development

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd crates/alerting && cargo run -p starter-alerting     # regenerate chart/files after changing rules
cargo deny check all                                     # advisories, licences, sources, bans
helm lint chart --set grafana.url=http://grafana.monitoring
```

CI (`.github/workflows/ci.yml`) runs all of the above, fails on stale generated files, parses every
PromQL expression with `promtool`, and renders every profile against the pinned upstream charts.
Pushing a `slack-relay-v<version>` tag builds the relay image for amd64 and arm64 and publishes it
to GHCR with an SBOM and provenance.

## Related

- [homelab-watcher](https://github.com/High-PO/homelab-watcher): a 3D "house" Grafana panel driven by real metrics, from the same homelab.

## License

[MIT](LICENSE)
