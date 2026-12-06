//! The Grafana webhook payload: parsed only after the signature is verified, checked against the
//! exact field list Grafana sends, then reduced to the few values the relay uses.

mod fields;
mod parse;
mod payload;
mod validate;

pub(crate) use parse::parse;
pub(crate) use validate::{Notification, Status};

use crate::config::RenderSettings;

/// The bounds a payload is validated against.
pub(crate) fn validate_rules(max_alerts: usize, render: &RenderSettings) -> validate::Rules<'_> {
    validate::Rules { max_alerts, render }
}
