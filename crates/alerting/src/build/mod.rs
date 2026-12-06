//! Turns rule declarations into provisioning files and the snapshot dashboard.

mod group;
mod query;
mod rule;

use std::collections::BTreeMap;

use serde_json::Value;

use crate::error::Result;
use crate::notification;
use crate::provisioning::File;
use crate::rules;
use crate::settings::Settings;
use crate::snapshot::{self, PanelSource};

/// Everything that gets written: file stem → provisioning file, plus the dashboard.
#[derive(Debug)]
pub(crate) struct Bundle {
    pub(crate) files: BTreeMap<String, File>,
    pub(crate) dashboard: Value,
}

pub(crate) fn build(settings: &Settings) -> Result<Bundle> {
    let mut files = BTreeMap::new();
    let mut panels: Vec<PanelSource> = Vec::new();

    for spec_group in rules::all(settings) {
        let (group, mut group_panels) = group::build(&spec_group, settings)?;
        panels.append(&mut group_panels);
        let _replaced = files.insert(format!("rules-{}", spec_group.name), File::rules(group));
    }

    // Contact points, the policy tree and templates go into ONE file (= one ConfigMap): as
    // separate ConfigMaps the sidecar reloads them one at a time, and a policy that references a
    // contact point that is not loaded yet fails with "Invalid format of the submitted route".
    let notifications = File::notifications(
        notification::contact_points(),
        notification::policy(),
        notification::templates(),
    );
    let _replaced = files.insert("notifications".to_owned(), notifications);

    let dashboard = snapshot::dashboard(panels, settings.datasource_uid())?;
    Ok(Bundle { files, dashboard })
}
