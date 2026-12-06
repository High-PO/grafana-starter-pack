use serde::Serialize;

use super::{ContactPoint, Group, Policy, Template};

/// One provisioning file. Empty sections are omitted.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct File {
    pub(crate) api_version: u8,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) groups: Vec<Group>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) contact_points: Vec<ContactPoint>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) policies: Vec<Policy>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) templates: Vec<Template>,
}

impl File {
    pub(crate) fn rules(group: Group) -> Self {
        Self {
            api_version: 1,
            groups: vec![group],
            contact_points: vec![],
            policies: vec![],
            templates: vec![],
        }
    }

    pub(crate) fn notifications(
        contact_points: Vec<ContactPoint>,
        policy: Policy,
        templates: Vec<Template>,
    ) -> Self {
        Self {
            api_version: 1,
            groups: vec![],
            contact_points,
            policies: vec![policy],
            templates,
        }
    }
}
