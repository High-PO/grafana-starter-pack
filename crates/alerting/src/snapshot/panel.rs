use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::model::{Op, RuleSpec};

/// What a snapshot panel needs from a rule.
#[derive(Debug, Clone)]
pub(crate) struct PanelSource {
    pub(crate) group: &'static str,
    pub(crate) id: u32,
    pub(crate) rule: RuleSpec,
}

const COLUMNS: u32 = 2;
const WIDTH: u32 = 12;
const HEIGHT: u32 = 9;

/// Grid position of the n-th panel in a two-column layout.
fn grid_pos(index: usize) -> Result<Value> {
    let n = u32::try_from(index).map_err(|_| Error::Overflow("panel index"))?;
    let column = n.checked_rem(COLUMNS).ok_or(Error::Overflow("panel column"))?;
    let row = n.checked_div(COLUMNS).ok_or(Error::Overflow("panel row"))?;
    let x = column.checked_mul(WIDTH).ok_or(Error::Overflow("panel x"))?;
    let y = row.checked_mul(HEIGHT).ok_or(Error::Overflow("panel y"))?;
    Ok(json!({ "x": x, "y": y, "w": WIDTH, "h": HEIGHT }))
}

/// Red above the threshold for `gt` rules, red below it for `lt` rules.
fn threshold_steps(op: Op, threshold: f64) -> Value {
    match op {
        Op::Gt => json!([{ "color": "green", "value": null }, { "color": "red", "value": threshold }]),
        Op::Lt => json!([{ "color": "red", "value": null }, { "color": "green", "value": threshold }]),
    }
}

pub(super) fn panel(index: usize, source: &PanelSource, datasource_uid: &str) -> Result<Value> {
    let rule = &source.rule;
    let datasource = json!({ "type": "prometheus", "uid": datasource_uid });
    Ok(json!({
        "id": source.id,
        "type": "timeseries",
        "title": rule.title,
        "description": rule.summary,
        "datasource": datasource,
        "gridPos": grid_pos(index)?,
        "targets": [{
            "refId": "A",
            "datasource": datasource,
            "expr": rule.expr,
            "range": true,
            "instant": false,
            "legendFormat": "__auto"
        }],
        "fieldConfig": {
            "defaults": {
                "unit": rule.unit.as_str(),
                "thresholds": { "mode": "absolute", "steps": threshold_steps(rule.op, rule.threshold) },
                "custom": {
                    "thresholdsStyle": { "mode": "line+area" },
                    "lineWidth": 2,
                    "fillOpacity": 0,
                    "showPoints": "never"
                }
            },
            "overrides": []
        },
        "options": {
            "legend": { "showLegend": true, "displayMode": "list", "placement": "bottom" },
            "tooltip": { "mode": "multi", "sort": "desc" }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid() {
        assert_eq!(grid_pos(0).unwrap(), json!({"x": 0, "y": 0, "w": 12, "h": 9}));
        assert_eq!(grid_pos(3).unwrap(), json!({"x": 12, "y": 9, "w": 12, "h": 9}));
    }
}
