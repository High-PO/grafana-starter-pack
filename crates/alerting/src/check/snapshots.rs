use std::collections::BTreeMap;

use serde_json::Value;

use crate::build::Bundle;
use crate::error::{Error, Result};
use crate::snapshot::DASHBOARD_UID;

/// Dashboard panel ids → titles. Fails on duplicate or malformed panels.
fn panels(dashboard: &Value) -> Result<BTreeMap<String, String>> {
    let invalid = || Error::InvalidRule {
        uid: DASHBOARD_UID.to_owned(),
        reason: "malformed panel".to_owned(),
    };
    let mut map = BTreeMap::new();
    let list = dashboard
        .get("panels")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    for panel in list {
        let id = panel.get("id").and_then(Value::as_u64).ok_or_else(invalid)?;
        let title = panel.get("title").and_then(Value::as_str).ok_or_else(invalid)?;
        if let Some(first) = map.insert(id.to_string(), title.to_owned()) {
            return Err(Error::DuplicatePanelId {
                id: u32::try_from(id).map_err(|_| Error::Overflow("panel id"))?,
                first,
                second: title.to_owned(),
            });
        }
    }
    Ok(map)
}

/// Every rule's `__panelId__` exists on the snapshot dashboard and shows that rule.
pub(super) fn check(bundle: &Bundle) -> Result<()> {
    let panels = panels(&bundle.dashboard)?;
    for rule in bundle
        .files
        .values()
        .flat_map(|f| &f.groups)
        .flat_map(|g| &g.rules)
    {
        let Some(id) = rule.annotations.get("__panelId__") else {
            continue;
        };
        let dashboard_ok =
            rule.annotations.get("__dashboardUid__").map(String::as_str) == Some(DASHBOARD_UID);
        if !dashboard_ok || panels.get(id) != Some(&rule.title) {
            return Err(Error::InvalidRule {
                uid: rule.uid.clone(),
                reason: format!("snapshot panel {id} missing"),
            });
        }
    }
    Ok(())
}
