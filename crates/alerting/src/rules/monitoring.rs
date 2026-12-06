//! The monitoring pipeline itself and blackbox probes.

use crate::model::{Op, RuleSpec, Severity, Unit};

pub(super) fn rules() -> Vec<RuleSpec> {
    vec![
        // vector(1) always returns 1, so this only fires when the query itself fails or returns
        // nothing: the datasource is down and every other rule is silently blind.
        RuleSpec::new(
            "platform-datasource-unreachable",
            "MetricsDatasourceUnreachable",
            "vector(1)",
            Op::Lt,
            1.0,
            "5m",
            Severity::Critical,
            "Grafana cannot query the metrics datasource",
        )
        .with_description(
            "Query errors and empty results are treated as firing. While this fires, all other rules are blind.",
        )
        .alert_on_no_data()
        .without_snapshot(),
        RuleSpec::new(
            "platform-target-down",
            "TargetDown",
            "100 * (1 - avg by (namespace, job) (up))",
            Op::Gt,
            10.0,
            "10m",
            Severity::Warning,
            r#"{{ printf "%.0f" (index .Values "A").Value }}% of {{ .Labels.namespace }}/{{ .Labels.job }} targets are down"#,
        )
        .with_unit(Unit::Percent),
        RuleSpec::new(
            "platform-probe-failed",
            "EndpointDown",
            "probe_success",
            Op::Lt,
            1.0,
            "5m",
            Severity::Critical,
            "{{ .Labels.instance }} is not responding (blackbox probe)",
        ),
    ]
}
