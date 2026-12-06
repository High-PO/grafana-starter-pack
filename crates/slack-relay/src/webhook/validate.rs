//! Semantic checks. Anything outside the expected shape is an error, not a guess.

use super::payload::{Payload, RawAlert};
use crate::config::RenderSettings;
use crate::error::RequestError;
use crate::panel::{PanelRef, parse_panel_url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Firing,
    Resolved,
}

impl Status {
    fn parse(raw: &str) -> Result<Self, RequestError> {
        match raw {
            "firing" => Ok(Self::Firing),
            "resolved" => Ok(Self::Resolved),
            _ => Err(RequestError::BadRequest("status_invalid")),
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Firing => "firing",
            Self::Resolved => "resolved",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Alert {
    pub(crate) generator_url: Option<String>,
    pub(crate) panel: Option<PanelRef>,
}

/// A validated notification.
#[derive(Debug, Clone)]
pub(crate) struct Notification {
    pub(crate) status: Status,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) alerts: Vec<Alert>,
}

/// Bounds the validation depends on.
#[derive(Debug)]
pub(crate) struct Rules<'a> {
    pub(crate) max_alerts: usize,
    pub(crate) render: &'a RenderSettings,
}

const MAX_TITLE_CHARS: usize = 1000;
const MAX_MESSAGE_CHARS: usize = 40_000;
const MAX_URL_CHARS: usize = 2048;

fn bounded_text(text: &str, max: usize, allow_newlines: bool, err: &'static str) -> Result<(), RequestError> {
    let ok = text.chars().count() <= max
        && text
            .chars()
            .all(|c| !c.is_control() || (allow_newlines && matches!(c, '\n' | '\t')));
    if ok {
        Ok(())
    } else {
        Err(RequestError::BadRequest(err))
    }
}

/// Absolute http(s) URL that cannot break out of Slack's `<url|label>` syntax.
fn link_url(raw: &str) -> Result<Option<String>, RequestError> {
    if raw.is_empty() {
        return Ok(None);
    }
    let shape_ok = raw.chars().count() <= MAX_URL_CHARS
        && (raw.starts_with("https://") || raw.starts_with("http://"))
        && raw
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '<' | '>' | '|' | '"' | '\\'));
    let parsed_ok = url::Url::parse(raw)
        .is_ok_and(|u| u.host_str().is_some() && u.username().is_empty() && u.password().is_none());
    if shape_ok && parsed_ok {
        Ok(Some(raw.to_owned()))
    } else {
        Err(RequestError::BadRequest("generator_url_invalid"))
    }
}

fn alert(raw: &RawAlert, rules: &Rules<'_>) -> Result<Alert, RequestError> {
    let _status = Status::parse(&raw.status)?;
    let panel = if raw.panel_url.is_empty() {
        None
    } else {
        let panel = parse_panel_url(&raw.panel_url).ok_or(RequestError::BadRequest("panel_url_invalid"))?;
        if !rules.render.allows(panel.dashboard_uid.as_str()) {
            return Err(RequestError::BadRequest("panel_dashboard_not_allowed"));
        }
        Some(panel)
    };
    Ok(Alert {
        generator_url: link_url(&raw.generator_url)?,
        panel,
    })
}

pub(super) fn validate(payload: &Payload, rules: &Rules<'_>) -> Result<Notification, RequestError> {
    let status = Status::parse(&payload.status)?;
    if payload.alerts.is_empty() || payload.alerts.len() > rules.max_alerts {
        return Err(RequestError::BadRequest("alert_count_out_of_range"));
    }
    bounded_text(&payload.title, MAX_TITLE_CHARS, false, "title_invalid")?;
    bounded_text(&payload.message, MAX_MESSAGE_CHARS, true, "message_invalid")?;
    let alerts = payload
        .alerts
        .iter()
        .map(|a| alert(a, rules))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Notification {
        status,
        title: payload.title.trim().to_owned(),
        message: payload.message.trim().to_owned(),
        alerts,
    })
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;
    use crate::config::{UnknownFields, testing};

    fn run(body: &str, unknown: UnknownFields) -> Result<Notification, RequestError> {
        let cfg = testing::config();
        parse(
            body.as_bytes(),
            unknown,
            &Rules {
                max_alerts: 3,
                render: &cfg.render,
            },
        )
    }

    const OK: &str = r#"{"receiver":"slack-default","status":"firing","title":"T","message":"m\nline","state":"alerting",
        "alerts":[{"status":"firing","labels":{},"generatorURL":"https://g.example/alerting/x/view",
                   "panelURL":"https://g.example/d/alert-snapshots?orgId=1&viewPanel=7"}]}"#;

    #[test]
    fn accepts_grafana_payload() {
        let n = run(OK, UnknownFields::Reject).unwrap();
        assert_eq!(n.status, Status::Firing);
        assert_eq!(n.alerts[0].panel.as_ref().unwrap().panel_id, 7);
    }

    #[test]
    fn unknown_field_policy() {
        let body = OK.replacen("\"receiver\"", "\"surprise\":1,\"receiver\"", 1);
        assert!(run(&body, UnknownFields::Reject).is_err());
        assert!(run(&body, UnknownFields::Ignore).is_ok());
    }

    #[test]
    fn rejects() {
        for bad in [
            OK.replace(r#""status":"firing","title""#, r#""status":"pending","title""#),
            OK.replace(r#""title":"T""#, r#""title":"a\u0000b""#),
            OK.replace(r#""title":"T""#, r#""title":5"#),
            OK.replace("https://g.example/alerting/x/view", "javascript:alert(1)"),
            OK.replace("https://g.example/alerting/x/view", "https://g.example/a|b"),
            OK.replace("alert-snapshots", "some-other-dashboard"),
            OK.replace("viewPanel=7", "viewPanel=x"),
            OK.replace(r#""alerts":[{"#, r#""alerts":[],"x":[{"#),
            "[]".to_owned(),
            "{".to_owned(),
        ] {
            assert!(
                run(&bad, UnknownFields::Ignore).is_err() || run(&bad, UnknownFields::Reject).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn rejects_too_many_alerts() {
        let one = r#"{"status":"firing"}"#;
        let body =
            format!(r#"{{"status":"firing","title":"T","message":"m","alerts":[{one},{one},{one},{one}]}}"#);
        assert_eq!(
            run(&body, UnknownFields::Reject).unwrap_err(),
            RequestError::BadRequest("alert_count_out_of_range")
        );
    }
}
