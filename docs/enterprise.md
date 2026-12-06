# Enterprise Grafana baseline

Every profile ships the same Grafana settings. This page explains each block and what to change
for your organisation. Search the profile files for `example.com` / `example.internal` to find the
placeholders.

## Checklist

| Area | Setting in the profile | Why |
|---|---|---|
| Availability | `replicas: 2`, `podDisruptionBudget.minAvailable: 1`, pod anti-affinity | survive a node drain or a node loss |
| State | `database.type: postgres`, `persistence.enabled: false` | SQLite cannot be shared by replicas |
| Alerting HA | `headlessService: true`, `unified_alerting.ha_peers` | replicas form one alertmanager cluster; one notification per alert |
| Secrets | `admin.existingSecret`, `envFromSecrets` | no credentials in values or ConfigMaps |
| Encryption key | `GF_SECURITY_SECRET_KEY` | same key on every replica; datasource secrets in the DB are encrypted with it |
| Login | `auth.generic_oauth`, `users.allow_sign_up: false`, `auth.anonymous.enabled: false` | SSO with group → role mapping |
| Browser security | `cookie_secure`, `strict_transport_security`, `content_security_policy` | HTTPS-only cookies, HSTS, CSP |
| Exposure | Ingress with TLS (or Gateway API `route`) | TLS terminated at the edge |
| Network | `networkPolicy.enabled: true` + starter-pack gossip policy | only the HTTP port and gossip between replicas |
| Privacy | `analytics.*: false`, `disable_gravatar` | no calls home, no Gravatar lookups |
| Logs | `log.console.format: json` | parseable by Loki / your log pipeline |
| Rendering | `imageRenderer` with 2 replicas, pinned tag | graphs in Slack alerts and PDF/PNG exports |
| Provisioning | sidecars for alerts, dashboards, datasources | everything in Git, nothing clicked together |
| Self-monitoring | `serviceMonitor.enabled` | the "Grafana Overview" dashboard and Grafana alerts |

## Database

Two or more replicas need a shared MySQL or PostgreSQL database. Use a managed instance (RDS,
Cloud SQL, Azure Database) or an operator (CloudNativePG, Zalando) with backups.

```sql
CREATE DATABASE grafana;
CREATE USER grafana WITH PASSWORD '...';
GRANT ALL PRIVILEGES ON DATABASE grafana TO grafana;
-- PostgreSQL 15+: the schema owner must be grafana
ALTER DATABASE grafana OWNER TO grafana;
```

The password goes into the `grafana-env` Secret as `GF_DATABASE_PASSWORD`. `ssl_mode: require`
is set; use `verify-full` plus `ca_cert_path` (mounted with `extraSecretMounts`) when your
database presents a certificate from a private CA.

Back up the database. It holds users, teams, permissions, folders, dashboards created in the UI,
alert state and silences. Provisioned resources can be recreated from Git; the rest cannot.

## Secrets

The Grafana chart fails the render if a password or client secret is written into `grafana.ini`
(`assertNoLeakedSecrets`). The profiles use two mechanisms:

- `admin.existingSecret: grafana-admin` (keys `admin-user`, `admin-password`)
- `envFromSecrets: [grafana-env]`. Every `GF_<SECTION>_<KEY>` environment variable overrides the
  matching `grafana.ini` key, so `GF_DATABASE_PASSWORD`, `GF_SECURITY_SECRET_KEY` and
  `GF_AUTH_GENERIC_OAUTH_CLIENT_SECRET` never appear in values.

Inside `grafana.ini` and datasource provisioning you can also use `$__env{VAR}` and
`$__file{/path}` (with `extraSecretMounts`). The image is distroless, so the `GF_*__FILE`
convention (which needs `/run.sh`) is rejected by the chart.

Where the Secrets come from is your choice: External Secrets Operator, Sealed Secrets, Vault
Agent / CSI, or the cloud secret store CSI driver. `examples/secrets.example.yaml` lists every key.

`GF_SECURITY_SECRET_KEY` must be identical on all replicas and must survive upgrades. Losing it
makes every encrypted datasource password unreadable.

## Single sign-on

The profile configures generic OIDC (Keycloak URLs as an example). For Okta, Entra ID (Azure AD),
Google or GitHub use the dedicated `auth.okta`, `auth.azuread`, `auth.google`, `auth.github`
sections; the role mapping works the same way.

```yaml
role_attribute_path: "contains(groups[*], 'grafana-admins') && 'Admin' || contains(groups[*], 'grafana-editors') && 'Editor' || 'Viewer'"
```

- The IdP must put a `groups` claim into the ID token or userinfo.
- `allow_sign_up: true` in `auth.generic_oauth` creates users on first login. The global
  `users.allow_sign_up: false` only disables the local sign-up form.
- `disable_login_form: false` keeps the local admin login as break-glass. Turn it off once SSO
  works and store the admin password in your vault.
- For team sync and fine-grained RBAC (Grafana Enterprise / Cloud), map IdP groups to teams.
- LDAP instead: `ldap.enabled: true`, `ldap.existingSecret` with an `ldap-toml` key, and
  `auth.ldap.enabled: true`.

## High availability

```yaml
replicas: 2
headlessService: true
grafana.ini:
  unified_alerting:
    ha_peers: '{{ include "grafana.fullname" . }}-headless:9094'
    ha_listen_address: "${POD_IP}:9094"
    ha_advertise_address: "${POD_IP}:9094"
```

- Every replica evaluates rules, and the replicas gossip on port 9094 to deduplicate notifications.
- `${POD_IP}` is set by the chart and expanded by Grafana.
- The chart's NetworkPolicy only allows the HTTP port. Enable
  `grafanaHA.gossipNetworkPolicy.enabled` in the starter-pack values. Without it the cluster
  splits and each replica sends its own copy of every notification.
- Sessions are stored in the database, so no sticky sessions are needed.
- Grafana 13.4+ adds an embedded NATS bus between replicas (`[nats] enabled = true` and
  `networkPolicy.natsCluster.enabled`). The profiles pin Grafana 13.3.2, where it is not available.
- `autoscaling` (HPA) is supported by the chart. Size it on CPU, and remember that every replica
  also evaluates every alert rule.

## Network exposure

The profile uses an Ingress with cert-manager. For Gateway API, disable `ingress` and use
`route.main` (beta in the chart). Behind a reverse proxy with a path prefix, set
`server.root_url` to the full URL with the prefix and `server.serve_from_sub_path: true`.

`networkPolicy.enabled: true` with `allowExternal: true` allows any source on the HTTP port (the
Ingress controller, the image renderer callback, the Slack relay). Tighten it with
`explicitNamespacesSelector` / `explicitIpBlocks` when you know where traffic comes from.
`networkPolicy.egress` can restrict which datasources Grafana may reach.

## Image renderer

Grafana renders panels by calling a separate headless Chromium service. The Slack relay uses it
through `/render/d-solo/...`. The profile runs 2 replicas with a pinned tag (the chart default is
`latest` with `pullPolicy: Always`). The chart creates a random shared token and a NetworkPolicy
that only lets Grafana reach the renderer.

Rendering is memory-hungry. Give it at least 1 GiB per replica and watch for OOMKilled restarts.

## Plugins

`plugins:` downloads plugins at start-up, which needs internet access and slows every restart.
For air-gapped or reproducible setups, bake plugins into an image and copy them with an
init container into an `emptyDir` mounted at `/var/lib/grafana/plugins`, or use
`sidecar.plugins`. Unsigned plugins also need `plugins.allow_loading_unsigned_plugins`.

## Grafana Enterprise

To run Grafana Enterprise, set `image.repository: grafana/grafana-enterprise` and mount the
license with `extraSecretMounts` at the path set in `grafana.ini` `enterprise.license_path`.
Everything else in the baseline stays the same.

## Upgrades

- Pin chart versions (the commands in [profiles.md](profiles.md) do) and read the chart's release
  notes before upgrading.
- kube-prometheus-stack does not upgrade its CRDs with `helm upgrade`. Enable `crds.upgradeJob`
  or apply the CRDs first.
- Grafana runs database migrations on start. Back up the database before a major Grafana upgrade.
  During a rolling upgrade, old and new pods briefly share the database.
- Run `helm diff upgrade` (helm-diff plugin) or let Argo CD / Flux show the diff before syncing.
