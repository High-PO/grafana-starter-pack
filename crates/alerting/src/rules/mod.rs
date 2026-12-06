//! The bundled rule groups. A group becomes one file (`rules-<name>.json`) and one ConfigMap.

mod kubernetes;
mod monitoring;
mod node;
mod promql;

use crate::model::RuleSpec;
use crate::settings::Settings;

/// A named group of rules evaluated together (every 60s).
#[derive(Debug)]
pub(crate) struct RuleGroup {
    pub(crate) name: &'static str,
    pub(crate) rules: Vec<RuleSpec>,
}

/// Evaluation interval of every group, in seconds.
pub(crate) const INTERVAL_SECONDS: u32 = 60;

/// All groups, sorted by name so output is deterministic.
pub(crate) fn all(settings: &Settings) -> Vec<RuleGroup> {
    let mut groups = vec![
        RuleGroup {
            name: "kubernetes",
            rules: kubernetes::rules(),
        },
        RuleGroup {
            name: "monitoring",
            rules: monitoring::rules(),
        },
        RuleGroup {
            name: "node",
            rules: node::rules(settings.node_exporter_job()),
        },
    ];
    groups.sort_by_key(|g| g.name);
    groups
}
