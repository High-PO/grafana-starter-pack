use std::collections::BTreeMap;

use serde::Serialize;

use super::Query;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Group {
    pub(crate) org_id: u8,
    pub(crate) name: String,
    pub(crate) folder: String,
    pub(crate) interval: String,
    pub(crate) rules: Vec<Rule>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rule {
    pub(crate) uid: String,
    pub(crate) title: String,
    pub(crate) condition: String,
    pub(crate) data: Vec<Query>,
    pub(crate) no_data_state: &'static str,
    pub(crate) exec_err_state: &'static str,
    #[serde(rename = "for")]
    pub(crate) for_duration: String,
    pub(crate) labels: BTreeMap<String, String>,
    pub(crate) annotations: BTreeMap<String, String>,
    pub(crate) is_paused: bool,
}
