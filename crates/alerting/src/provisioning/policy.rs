use serde::Serialize;

/// Root of the notification policy tree.
#[derive(Debug, Serialize)]
pub(crate) struct Policy {
    #[serde(rename = "orgId")]
    pub(crate) org_id: u8,
    pub(crate) receiver: String,
    pub(crate) group_by: Vec<&'static str>,
    pub(crate) group_wait: &'static str,
    pub(crate) group_interval: &'static str,
    pub(crate) repeat_interval: &'static str,
    pub(crate) routes: Vec<Route>,
}

/// A child route. The first matching route wins.
#[derive(Debug, Serialize)]
pub(crate) struct Route {
    pub(crate) receiver: String,
    pub(crate) object_matchers: Vec<Matcher>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group_wait: Option<&'static str>,
    pub(crate) repeat_interval: &'static str,
}

/// `[label, "=", value]`
#[derive(Debug, Serialize)]
pub(crate) struct Matcher(
    pub(crate) &'static str,
    pub(crate) &'static str,
    pub(crate) &'static str,
);
