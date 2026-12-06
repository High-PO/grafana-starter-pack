use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ContactPoint {
    pub(crate) org_id: u8,
    pub(crate) name: String,
    pub(crate) receivers: Vec<Receiver>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Receiver {
    pub(crate) uid: String,
    #[serde(rename = "type")]
    pub(crate) kind: &'static str,
    pub(crate) settings: WebhookSettings,
    pub(crate) disable_resolve_message: bool,
}

/// Grafana webhook integration settings (grafana/alerting receivers/webhook).
#[derive(Debug, Serialize)]
pub(crate) struct WebhookSettings {
    pub(crate) url: String,
    #[serde(rename = "httpMethod")]
    pub(crate) http_method: &'static str,
    #[serde(rename = "maxAlerts")]
    pub(crate) max_alerts: u16,
    pub(crate) title: String,
    pub(crate) message: String,
    #[serde(rename = "hmacConfig")]
    pub(crate) hmac_config: HmacConfig,
}

/// Grafana signs the body with HMAC-SHA256 over `"<timestamp>:<body>"`.
#[derive(Debug, Serialize)]
pub(crate) struct HmacConfig {
    pub(crate) secret: &'static str,
    pub(crate) header: &'static str,
    #[serde(rename = "timestampHeader")]
    pub(crate) timestamp_header: &'static str,
}
