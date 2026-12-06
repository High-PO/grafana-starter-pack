//! Node health, curated from the kube-prometheus-stack defaults (node-exporter, kubelet).

use super::promql::{FS_FILTER, WITH_NODENAME, fs_used_ratio};
use crate::model::{Op, RuleSpec, Severity, Unit};

/// `job` must already be validated as a PromQL-safe label value (see `Settings`).
pub(super) fn rules(job: &str) -> Vec<RuleSpec> {
    vec![
        RuleSpec::new(
            "platform-node-exporter-down",
            "NodeExporterDown",
            format!(r#"up{{job="{job}"}}"#),
            Op::Lt,
            1.0,
            "5m",
            Severity::Critical,
            "{{ .Labels.instance }} node-exporter is not responding",
        )
        .with_description("The node may be down or unreachable from Prometheus."),
        RuleSpec::new(
            "platform-node-not-ready",
            "NodeNotReady",
            r#"kube_node_status_condition{condition="Ready", status="true"}"#,
            Op::Lt,
            1.0,
            "5m",
            Severity::Critical,
            "Node {{ .Labels.node }} is NotReady",
        ),
        RuleSpec::new(
            "platform-node-pressure",
            "NodePressure",
            r#"max by (node, condition) (kube_node_status_condition{condition=~"DiskPressure|MemoryPressure|PIDPressure", status="true"})"#,
            Op::Gt,
            0.0,
            "5m",
            Severity::Warning,
            "Node {{ .Labels.node }} has {{ .Labels.condition }}",
        ),
        RuleSpec::new(
            "platform-node-fs-almost-full",
            "NodeFilesystemAlmostFull",
            fs_used_ratio(),
            Op::Gt,
            0.85,
            "15m",
            Severity::Warning,
            r#"{{ .Labels.nodename }} {{ .Labels.mountpoint }} is {{ humanizePercentage (index .Values "A").Value }} full"#,
        )
        .with_unit(Unit::Ratio),
        RuleSpec::new(
            "platform-node-fs-full",
            "NodeFilesystemFull",
            fs_used_ratio(),
            Op::Gt,
            0.95,
            "5m",
            Severity::Critical,
            r#"{{ .Labels.nodename }} {{ .Labels.mountpoint }} is {{ humanizePercentage (index .Values "A").Value }} full"#,
        )
        .with_description(
            "Pods on this node will start failing writes. Local PersistentVolumes on the same disk are affected too.",
        )
        .with_unit(Unit::Ratio),
        // Static thresholds catch a disk that fills up within hours too late.
        RuleSpec::new(
            "platform-node-fs-filling-up",
            "NodeFilesystemFillingUp",
            format!(
                "min by (instance, mountpoint) (predict_linear(node_filesystem_avail_bytes{{{FS_FILTER}}}[6h], 24 * 3600)){WITH_NODENAME}"
            ),
            Op::Lt,
            0.0,
            "1h",
            Severity::Critical,
            "{{ .Labels.nodename }} {{ .Labels.mountpoint }} is predicted to fill up within 24h",
        )
        .with_description("Linear prediction from the growth rate of the last 6 hours.")
        .with_unit(Unit::Bytes),
        RuleSpec::new(
            "platform-node-memory-high",
            "NodeMemoryHigh",
            format!("1 - node_memory_MemAvailable_bytes / node_memory_MemTotal_bytes{WITH_NODENAME}"),
            Op::Gt,
            0.95,
            "15m",
            Severity::Warning,
            r#"{{ .Labels.nodename }} memory is {{ humanizePercentage (index .Values "A").Value }} used"#,
        )
        .with_unit(Unit::Ratio),
        RuleSpec::new(
            "platform-node-cpu-high",
            "NodeCPUHigh",
            format!(r#"1 - avg by (instance) (rate(node_cpu_seconds_total{{mode="idle"}}[5m])){WITH_NODENAME}"#),
            Op::Gt,
            0.9,
            "30m",
            Severity::Warning,
            r#"{{ .Labels.nodename }} CPU is {{ humanizePercentage (index .Values "A").Value }} busy (30m)"#,
        )
        .with_unit(Unit::Ratio),
    ]
}
