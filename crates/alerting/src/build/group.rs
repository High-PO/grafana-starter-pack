use super::rule;
use crate::error::Result;
use crate::provisioning::{Group, ORG_ID};
use crate::rules::{INTERVAL_SECONDS, RuleGroup};
use crate::settings::Settings;
use crate::snapshot::PanelSource;

/// One rule group plus the snapshot panels of its rules.
pub(super) fn build(spec: &RuleGroup, settings: &Settings) -> Result<(Group, Vec<PanelSource>)> {
    let mut rules = Vec::with_capacity(spec.rules.len());
    let mut panels = Vec::new();
    for rule_spec in &spec.rules {
        rule_spec.validate()?;
        let (rule, panel) = rule::build(spec.name, rule_spec, settings)?;
        rules.push(rule);
        panels.extend(panel);
    }
    let group = Group {
        org_id: ORG_ID,
        name: spec.name.to_owned(),
        folder: settings.folder().to_owned(),
        interval: format!("{INTERVAL_SECONDS}s"),
        rules,
    };
    Ok((group, panels))
}
