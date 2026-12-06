//! Contact points, the notification policy tree and the Slack message templates.
//!
//! Every contact point is a Grafana webhook to the slack-relay (`/send/<channel>`). Grafana's own
//! Slack integration posts the graph as a thread reply with a "Firing: ..." comment; the relay
//! posts text and graph as one message. See docs/slack-relay.md.

mod contact_points;
mod policy;
mod templates;

pub(crate) use contact_points::contact_points;
pub(crate) use policy::policy;
pub(crate) use templates::templates;

/// Replaced by the Helm chart with `http://<relay>.<namespace>.svc:<port>/send/`, so the generated
/// files do not depend on the namespace or release name.
pub(crate) const RELAY_URL_PLACEHOLDER: &str = "__SLACK_RELAY_URL__";

/// The only `$` allowed in generated files: Grafana expands it from its own environment when it
/// loads the file, so the HMAC secret never appears in Git or in a ConfigMap.
pub(crate) const HMAC_SECRET_ENV: &str = "$SLACK_RELAY_HMAC_SECRET";
pub(crate) const SIGNATURE_HEADER: &str = "X-Grafana-Alerting-Signature";
pub(crate) const TIMESTAMP_HEADER: &str = "X-Grafana-Alerting-Timestamp";

/// Upper bound of alerts per webhook. Grafana truncates beyond it (`truncatedAlerts`).
pub(crate) const MAX_ALERTS_PER_WEBHOOK: u16 = 50;

pub(crate) const SLACK_DEFAULT: &str = "slack-default";
pub(crate) const SLACK_ONCALL: &str = "slack-oncall";
pub(crate) const SLACK_EVENTS: &str = "slack-events";
