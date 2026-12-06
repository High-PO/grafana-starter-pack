use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Template {
    pub(crate) org_id: u8,
    pub(crate) name: &'static str,
    #[serde(rename = "template")]
    pub(crate) body: &'static str,
}
