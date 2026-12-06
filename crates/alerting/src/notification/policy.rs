use super::{SLACK_DEFAULT, SLACK_EVENTS, SLACK_ONCALL};
use crate::provisioning::{Matcher, ORG_ID, Policy, Route};

/// ```text
/// default              → slack-default, repeat every 4h
/// kind=event           → slack-events, sent at once, repeat 24h, no resolved message
/// severity=critical    → slack-oncall, repeat every 1h
/// ```
/// Add team routes (team=payments → slack-payments) before the severity route.
pub(crate) fn policy() -> Policy {
    Policy {
        org_id: ORG_ID,
        receiver: SLACK_DEFAULT.to_owned(),
        group_by: vec!["grafana_folder", "alertname"],
        group_wait: "30s",
        group_interval: "5m",
        repeat_interval: "4h",
        routes: vec![
            Route {
                receiver: SLACK_EVENTS.to_owned(),
                object_matchers: vec![Matcher("kind", "=", "event")],
                group_wait: Some("5s"),
                repeat_interval: "24h",
            },
            Route {
                receiver: SLACK_ONCALL.to_owned(),
                object_matchers: vec![Matcher("severity", "=", "critical")],
                group_wait: None,
                repeat_interval: "1h",
            },
        ],
    }
}
