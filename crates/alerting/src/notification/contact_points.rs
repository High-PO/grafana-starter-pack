use super::{
    HMAC_SECRET_ENV, MAX_ALERTS_PER_WEBHOOK, RELAY_URL_PLACEHOLDER, SIGNATURE_HEADER, SLACK_DEFAULT,
    SLACK_EVENTS, SLACK_ONCALL, TIMESTAMP_HEADER,
};
use crate::provisioning::{ContactPoint, HmacConfig, ORG_ID, Receiver, WebhookSettings};

/// Which message templates a contact point renders.
#[derive(Debug, Clone, Copy)]
enum Templates {
    /// Firing / resolved state notifications.
    State,
    /// "Something happened" notifications: no resolved message.
    Event,
}

impl Templates {
    const fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::State => ("starter.slack.title", "starter.slack.text"),
            Self::Event => ("starter.slack.event.title", "starter.slack.event.text"),
        }
    }

    const fn sends_resolved(self) -> bool {
        matches!(self, Self::State)
    }
}

fn webhook(name: &str, channel: &str, templates: Templates) -> ContactPoint {
    let (title, text) = templates.names();
    ContactPoint {
        org_id: ORG_ID,
        name: name.to_owned(),
        receivers: vec![Receiver {
            uid: name.to_owned(),
            kind: "webhook",
            settings: WebhookSettings {
                url: format!("{RELAY_URL_PLACEHOLDER}{channel}"),
                http_method: "POST",
                max_alerts: MAX_ALERTS_PER_WEBHOOK,
                title: format!(r#"{{{{ template "{title}" . }}}}"#),
                message: format!(r#"{{{{ template "{text}" . }}}}"#),
                hmac_config: HmacConfig {
                    secret: HMAC_SECRET_ENV,
                    header: SIGNATURE_HEADER,
                    timestamp_header: TIMESTAMP_HEADER,
                },
            },
            disable_resolve_message: !templates.sends_resolved(),
        }],
    }
}

/// `slack-default` → relay channel `default`, `slack-oncall` → `oncall`,
/// `slack-events` → `default` without resolved messages.
pub(crate) fn contact_points() -> Vec<ContactPoint> {
    vec![
        webhook(SLACK_DEFAULT, "default", Templates::State),
        webhook(SLACK_ONCALL, "oncall", Templates::State),
        webhook(SLACK_EVENTS, "default", Templates::Event),
    ]
}
