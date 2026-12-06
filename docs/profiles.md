# Install profiles

Three ways to run Grafana on Kubernetes. All three share the same enterprise Grafana baseline
([enterprise.md](enterprise.md)) and the same add-on chart (`chart/`). Only where Grafana comes from
and where the datasource / dashboards come from differ.

| | A. KPS bundled Grafana | B. KPS + separate Grafana | C. Standalone Grafana |
|---|---|---|---|
| Charts | kube-prometheus-stack | kube-prometheus-stack (`grafana.enabled=false`) + grafana | grafana |
| Grafana lifecycle | tied to the KPS release | independent | independent |
| Metrics backend | in-cluster Prometheus | in-cluster Prometheus | anything Prometheus-compatible (Mimir, Thanos, AMP, ...) |
| Datasource | KPS ConfigMap (`uid: prometheus`) | KPS ConfigMap (`uid: prometheus`) | `datasources:` in Grafana values |
| Kubernetes dashboards | KPS ConfigMaps | KPS ConfigMaps (`forceDeployDashboards`) | bring your own |
| Good for | one cluster, one team | platform team owns Grafana, upgrades it separately | central Grafana for many clusters |

Versions the profiles were rendered against:

| Chart | Version | App |
|---|---|---|
| `oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack` | 94.5.0 | operator v0.95.2, Prometheus v3.16 |
| `oci://ghcr.io/grafana-community/helm-charts/grafana` | 14.7.1 | Grafana 13.3.2 |
| `grafana/grafana-image-renderer` | v5.12.12 | |

> The Grafana chart moved from `grafana/helm-charts` to `grafana-community/helm-charts` (OCI).
> kube-prometheus-stack already uses the new one as its subchart (also 14.7.1), so profile A and
> profile B run the same Grafana chart.

Conventions used in every profile (change them consistently if you change them):

- namespace `monitoring`
- KPS release `kps` with `fullnameOverride: kps` → `kps-prometheus`, `kps-operator`, bundled Grafana `kps-grafana`
- separate Grafana release `grafana` → Service `grafana`, headless Service `grafana-headless`
- starter-pack release `starter` with `fullnameOverride: starter` → `starter-slack-relay`

## Common steps

```bash
kubectl create namespace monitoring
# Secrets: grafana-admin, grafana-env (examples/secrets.example.yaml, docs/enterprise.md#secrets)
# A PostgreSQL database "grafana" reachable from the cluster (enterprise.md#database)
```

After Grafana is up, create the Slack relay Secret ([slack-relay.md](slack-relay.md)) and install
the add-on chart:

```bash
helm upgrade --install starter ./chart -n monitoring -f profiles/<profile>/values-starter-pack.yaml
```

The add-on chart must be installed into **Grafana's namespace**: the Grafana sidecars only watch
their own namespace unless `sidecar.*.searchNamespace` is set.

## A. kube-prometheus-stack with its bundled Grafana

```bash
helm upgrade --install kps oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack \
  --version 94.5.0 -n monitoring -f profiles/a-kps-bundled-grafana/values-kube-prometheus-stack.yaml
```

What the profile changes compared to the KPS defaults:

- **Alerting moves to Grafana.** `alertmanager.enabled: false`; the alerting groups of
  `defaultRules` are turned off, the recording groups stay on (the bundled dashboards need them).
  `defaultRules.create: false` would remove the recording rules too.
- `grafana.sidecar.datasources.alertmanager.enabled: false`: the Alertmanager datasource is not
  gated by `alertmanager.enabled`, so without this Grafana gets a datasource pointing at nothing.
- `*SelectorNilUsesHelmValues: false`: by default Prometheus only picks up ServiceMonitors,
  PodMonitors, Probes, ScrapeConfigs and PrometheusRules labelled `release: kps`, which silently
  ignores application teams' monitors.
- Prometheus gets a PVC (`storageSpec`), `retention` / `retentionSize`, resources and an
  `externalLabels.cluster`. By default it runs on emptyDir.
- `fullnameOverride: kps`. KPS truncates names to 26 characters, so the default name depends on the
  release name. Set it at first install only (it renames the PVCs).
- The enterprise Grafana baseline under `grafana:`, plus the alerts sidecar and a folder annotation
  (`grafana_folder: Kubernetes`) on the bundled dashboards.

## B. kube-prometheus-stack without Grafana + separate Grafana

```bash
helm upgrade --install kps oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack \
  --version 94.5.0 -n monitoring -f profiles/b-kps-separate-grafana/values-kube-prometheus-stack.yaml
helm upgrade --install grafana oci://ghcr.io/grafana-community/helm-charts/grafana \
  --version 14.7.1 -n monitoring -f profiles/b-kps-separate-grafana/values-grafana.yaml
```

- KPS: `grafana.enabled: false` with `forceDeployDashboards: true` and
  `forceDeployDatasources: true`. KPS keeps creating the dashboard ConfigMaps
  (`grafana_dashboard: "1"`) and the datasource ConfigMap (`grafana_datasource: "1"`,
  uid `prometheus`, `http://kps-prometheus.monitoring:9090/`).
- Grafana: the dashboards and datasources sidecars use the same labels. Both releases are in
  `monitoring`, so the default `searchNamespace` (own namespace) is enough. If you split
  namespaces, set `grafana.namespaceOverride` in KPS or `sidecar.*.searchNamespace` in Grafana.
- Grafana's `serviceMonitor` carries `release: kps`, so the bundled "Grafana Overview" dashboard has data.
- Upgrading Grafana no longer touches Prometheus, and the reverse.

## C. Standalone Grafana

```bash
helm upgrade --install grafana oci://ghcr.io/grafana-community/helm-charts/grafana \
  --version 14.7.1 -n monitoring --create-namespace -f profiles/c-standalone-grafana/values-grafana.yaml
```

- The datasource is provisioned from `datasources:` (the datasources sidecar is off; the chart does
  not allow both for the same type). The example points at a Mimir gateway with an
  `X-Scope-OrgID` tenant header.
- The starter-pack alert rules query uid `prometheus`. If your datasource uid differs, regenerate:
  `cd crates/alerting && cargo run -p starter-alerting -- --datasource-uid <uid>`.
- The bundled rules use kube-state-metrics and node-exporter metrics. A central Grafana for several
  clusters usually wants `cluster` in the rule labels and summaries: add it in `crates/alerting/src/rules`.
- No Kubernetes dashboards are shipped. Import the ones you need as `grafana_dashboard` ConfigMaps
  (the dashboards sidecar is on), or point at a shared dashboards repository.

## Keeping Alertmanager instead

If you already route alerts through Alertmanager (PagerDuty, Opsgenie, ...), keep
`alertmanager.enabled: true`, keep the `defaultRules`, and use the starter pack only for the
snapshot dashboard, or point Grafana-managed rules at Alertmanager as an external alertmanager.
Running both systems with overlapping rules pages people twice; pick one alerting brain.
