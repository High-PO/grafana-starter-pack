use crate::model::Op;
use crate::provisioning::Query;
use crate::provisioning::query_parts::{
    Condition, Evaluator, Model, PrometheusModel, ThresholdModel, TimeRange,
};

/// Server-side expressions run on Grafana's `__expr__` datasource.
const EXPRESSION_DATASOURCE: &str = "__expr__";

/// `A`: the PromQL instant query.
pub(super) fn prometheus(expr: &str, datasource_uid: &str, lookback: u32) -> Query {
    Query {
        ref_id: "A",
        datasource_uid: datasource_uid.to_owned(),
        relative_time_range: TimeRange {
            from: lookback,
            to: 0,
        },
        model: Model::Prometheus(PrometheusModel {
            expr: expr.to_owned(),
            instant: true,
            range: false,
            ref_id: "A",
        }),
    }
}

/// `B`: `A <op> threshold`, the rule condition.
pub(super) fn threshold(op: Op, value: f64, lookback: u32) -> Query {
    Query {
        ref_id: "B",
        datasource_uid: EXPRESSION_DATASOURCE.to_owned(),
        relative_time_range: TimeRange {
            from: lookback,
            to: 0,
        },
        model: Model::Threshold(ThresholdModel {
            conditions: vec![Condition {
                evaluator: Evaluator {
                    params: vec![value],
                    kind: op.as_str(),
                },
            }],
            expression: "A",
            ref_id: "B",
            kind: "threshold",
        }),
    }
}
