//! Grafana file-provisioning format (`/etc/grafana/provisioning/alerting/*.json`).
//! <https://grafana.com/docs/grafana/latest/alerting/set-up/provision-alerting-resources/file-provisioning/>
//!
//! Plain serde structs: the JSON is exactly the field list below, nothing implicit.

mod contact_point;
mod file;
mod policy;
pub(crate) mod query_parts {
    //! Building blocks of a [`super::Query`].
    pub(crate) use super::query::{Condition, Evaluator, Model, PrometheusModel, ThresholdModel, TimeRange};
}
mod query;
mod rule;
mod template;

pub(crate) use contact_point::{ContactPoint, HmacConfig, Receiver, WebhookSettings};
pub(crate) use file::File;
pub(crate) use policy::{Matcher, Policy, Route};
pub(crate) use query::Query;
pub(crate) use rule::{Group, Rule};
pub(crate) use template::Template;

/// Every resource belongs to the main organisation.
pub(crate) const ORG_ID: u8 = 1;
