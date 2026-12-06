//! The fields the relay reads. Required fields must be present with the right JSON type.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(super) struct Payload {
    pub(super) status: String,
    pub(super) title: String,
    pub(super) message: String,
    pub(super) alerts: Vec<RawAlert>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawAlert {
    pub(super) status: String,
    #[serde(rename = "generatorURL", default)]
    pub(super) generator_url: String,
    #[serde(rename = "panelURL", default)]
    pub(super) panel_url: String,
}
