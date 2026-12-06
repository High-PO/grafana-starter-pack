use crate::provisioning::{ORG_ID, Template};

/// No `$` anywhere: Grafana would expand it as an environment variable. No Slack link syntax
/// either: the relay escapes all text, so URLs are printed plainly (Slack links them itself).
const SLACK: &str = r#"{{ define "starter.slack.title" -}}
{{ if eq .Status "firing" }}🔴 Firing {{ len .Alerts.Firing }}{{ else }}✅ Resolved{{ end }} · {{ .CommonLabels.alertname }}
{{- end }}

{{ define "starter.slack.text" -}}
{{ range .Alerts -}}
{{ if eq .Status "firing" }}•{{ else }}◦{{ end }} *[{{ .Labels.severity }}]* {{ .Annotations.summary }}
{{ if .Annotations.description }}    {{ .Annotations.description }}
{{ end -}}
{{ if .Annotations.runbook_url }}    Runbook: {{ .Annotations.runbook_url }}
{{ end -}}
{{ end -}}
{{- end }}

{{ define "starter.slack.event.title" -}}
{{ range .Alerts.Firing }}{{ .Annotations.summary }}
{{ end -}}
{{- end }}

{{ define "starter.slack.event.text" -}}
{{ range .Alerts.Firing }}{{ .Annotations.description }}
{{ end -}}
{{- end }}"#;

pub(crate) fn templates() -> Vec<Template> {
    vec![Template {
        org_id: ORG_ID,
        name: "starter-slack",
        body: SLACK,
    }]
}
