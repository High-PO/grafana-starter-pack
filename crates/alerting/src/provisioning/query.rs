use serde::Serialize;

/// One step of a rule: a datasource query or a server-side expression.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Query {
    pub(crate) ref_id: &'static str,
    pub(crate) datasource_uid: String,
    pub(crate) relative_time_range: TimeRange,
    pub(crate) model: Model,
}

/// Seconds before now.
#[derive(Debug, Serialize)]
pub(crate) struct TimeRange {
    pub(crate) from: u32,
    pub(crate) to: u32,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Model {
    Prometheus(PrometheusModel),
    Threshold(ThresholdModel),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrometheusModel {
    pub(crate) expr: String,
    pub(crate) instant: bool,
    pub(crate) range: bool,
    pub(crate) ref_id: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThresholdModel {
    pub(crate) conditions: Vec<Condition>,
    pub(crate) expression: &'static str,
    pub(crate) ref_id: &'static str,
    #[serde(rename = "type")]
    pub(crate) kind: &'static str,
}

#[derive(Debug, Serialize)]
pub(crate) struct Condition {
    pub(crate) evaluator: Evaluator,
}

#[derive(Debug, Serialize)]
pub(crate) struct Evaluator {
    pub(crate) params: Vec<f64>,
    #[serde(rename = "type")]
    pub(crate) kind: &'static str,
}
