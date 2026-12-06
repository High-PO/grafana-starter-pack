//! Workload rules (based on the kubernetes-apps / kubernetes-storage defaults).

use crate::model::{Op, RuleSpec, Severity, Unit};

const POD_NOT_READY: &str = r#"sum by (namespace, pod) (
  max by (namespace, pod) (kube_pod_status_phase{phase=~"Pending|Unknown|Failed"})
  * on (namespace, pod) group_left ()
  topk by (namespace, pod) (1, max by (namespace, pod) (kube_pod_owner{owner_kind!="Job"}))
)"#;

const OOM_KILLED: &str = r#"sum by (namespace, pod, container) (
  increase(kube_pod_container_status_restarts_total[15m]) > 0
  and on (namespace, pod, container)
  kube_pod_container_status_last_terminated_reason{reason="OOMKilled"} == 1
)"#;

pub(super) fn rules() -> Vec<RuleSpec> {
    vec![
        RuleSpec::new(
            "platform-pod-crashlooping",
            "PodCrashLooping",
            r#"max by (namespace, pod, container) (kube_pod_container_status_waiting_reason{reason="CrashLoopBackOff"})"#,
            Op::Gt,
            0.0,
            "10m",
            Severity::Warning,
            "{{ .Labels.namespace }}/{{ .Labels.pod }} ({{ .Labels.container }}) is in CrashLoopBackOff",
        ),
        // Pods owned by Jobs (finished or failed batch runs) are excluded.
        RuleSpec::new(
            "platform-pod-not-ready",
            "PodNotReady",
            POD_NOT_READY,
            Op::Gt,
            0.0,
            "15m",
            Severity::Warning,
            "{{ .Labels.namespace }}/{{ .Labels.pod }} has not been ready for 15m",
        ),
        RuleSpec::new(
            "platform-deployment-replicas",
            "DeploymentReplicasMismatch",
            "kube_deployment_spec_replicas - kube_deployment_status_replicas_available",
            Op::Gt,
            0.0,
            "15m",
            Severity::Warning,
            "Deployment {{ .Labels.namespace }}/{{ .Labels.deployment }} is missing available replicas",
        ),
        RuleSpec::new(
            "platform-statefulset-replicas",
            "StatefulSetReplicasMismatch",
            "kube_statefulset_replicas - kube_statefulset_status_replicas_ready",
            Op::Gt,
            0.0,
            "15m",
            Severity::Warning,
            "StatefulSet {{ .Labels.namespace }}/{{ .Labels.statefulset }} is missing ready replicas",
        ),
        RuleSpec::new(
            "platform-daemonset-unavailable",
            "DaemonSetUnavailable",
            "kube_daemonset_status_desired_number_scheduled - kube_daemonset_status_number_available",
            Op::Gt,
            0.0,
            "15m",
            Severity::Warning,
            "DaemonSet {{ .Labels.namespace }}/{{ .Labels.daemonset }} is not running on every node",
        ),
        RuleSpec::new(
            "platform-container-oomkilled",
            "ContainerOOMKilled",
            OOM_KILLED,
            Op::Gt,
            0.0,
            "0s",
            Severity::Warning,
            "{{ .Labels.namespace }}/{{ .Labels.pod }} ({{ .Labels.container }}) was OOMKilled",
        )
        .with_description("The container exceeded its memory limit and was restarted."),
        RuleSpec::new(
            "platform-pvc-almost-full",
            "PersistentVolumeAlmostFull",
            "max by (namespace, persistentvolumeclaim) (kubelet_volume_stats_used_bytes / kubelet_volume_stats_capacity_bytes)",
            Op::Gt,
            0.85,
            "15m",
            Severity::Warning,
            r#"PVC {{ .Labels.namespace }}/{{ .Labels.persistentvolumeclaim }} is {{ humanizePercentage (index .Values "A").Value }} full"#,
        )
        .with_unit(Unit::Ratio),
        RuleSpec::new(
            "platform-job-failed",
            "JobFailed",
            "max by (namespace, job_name) (kube_job_status_failed)",
            Op::Gt,
            0.0,
            "0s",
            Severity::Warning,
            "Job {{ .Labels.namespace }}/{{ .Labels.job_name }} failed",
        )
        .with_description("For CronJobs this stays firing until the failed Job is removed from the history."),
    ]
}
