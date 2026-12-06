use std::collections::BTreeMap;

use super::query;
use crate::error::Result;
use crate::model::{RuleSpec, Snapshot};
use crate::provisioning::{Query, Rule};
use crate::settings::Settings;
use crate::snapshot::{self, DASHBOARD_UID, PanelSource};

/// Lookback of every query, in seconds.
const LOOKBACK_SECONDS: u32 = 600;

fn labels(spec: &RuleSpec) -> BTreeMap<String, String> {
    let mut labels: BTreeMap<String, String> = spec
        .labels
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let _previous = labels.insert("severity".to_owned(), spec.severity.as_str().to_owned());
    labels
}

fn annotations(spec: &RuleSpec, panel_id: Option<u32>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let _ = map.insert("summary".to_owned(), spec.summary.to_owned());
    if let Some(text) = spec.description {
        let _ = map.insert("description".to_owned(), text.to_owned());
    }
    if let Some(url) = spec.runbook_url {
        let _ = map.insert("runbook_url".to_owned(), url.to_owned());
    }
    if let Some(id) = panel_id {
        let _ = map.insert("__dashboardUid__".to_owned(), DASHBOARD_UID.to_owned());
        let _ = map.insert("__panelId__".to_owned(), id.to_string());
    }
    map
}

const fn states(spec: &RuleSpec) -> (&'static str, &'static str) {
    if spec.alert_on_no_data {
        ("Alerting", "Alerting")
    } else {
        ("OK", "Error")
    }
}

fn data(spec: &RuleSpec, settings: &Settings) -> Vec<Query> {
    vec![
        query::prometheus(&spec.expr, settings.datasource_uid(), LOOKBACK_SECONDS),
        query::threshold(spec.op, spec.threshold, LOOKBACK_SECONDS),
    ]
}

/// The provisioning rule and, unless the rule opts out, its snapshot panel.
pub(super) fn build(
    group: &'static str,
    spec: &RuleSpec,
    settings: &Settings,
) -> Result<(Rule, Option<PanelSource>)> {
    let panel = match spec.snapshot {
        Snapshot::Attach => Some(PanelSource {
            group,
            id: snapshot::panel_id(spec.uid)?,
            rule: spec.clone(),
        }),
        Snapshot::Skip => None,
    };
    let (no_data_state, exec_err_state) = states(spec);
    let rule = Rule {
        uid: spec.uid.to_owned(),
        title: spec.title.to_owned(),
        condition: "B".to_owned(),
        data: data(spec, settings),
        no_data_state,
        exec_err_state,
        for_duration: spec.for_duration.to_owned(),
        labels: labels(spec),
        annotations: annotations(spec, panel.as_ref().map(|p| p.id)),
        is_paused: false,
    };
    Ok((rule, panel))
}
