{{- define "gsp.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" }}
{{- end }}

{{- define "gsp.fullname" -}}
{{- if .Values.fullnameOverride }}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- $name := default .Chart.Name .Values.nameOverride }}
{{- if contains $name .Release.Name }}
{{- .Release.Name | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" }}
{{- end }}
{{- end }}
{{- end }}

{{- define "gsp.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" }}
app.kubernetes.io/part-of: {{ include "gsp.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end }}

{{- define "gsp.relay.name" -}}
{{- printf "%s-slack-relay" (include "gsp.fullname" .) | trunc 63 | trimSuffix "-" }}
{{- end }}

{{- define "gsp.relay.selectorLabels" -}}
app.kubernetes.io/name: slack-relay
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/* Base URL the generated webhook contact points post to. */}}
{{- define "gsp.webhookBaseURL" -}}
{{- if .Values.alerting.webhookBaseURL }}
{{- .Values.alerting.webhookBaseURL }}
{{- else if .Values.slackRelay.enabled }}
{{- printf "http://%s.%s.svc:%v/send/" (include "gsp.relay.name" .) .Release.Namespace .Values.slackRelay.service.port }}
{{- else }}
{{- fail "alerting.enabled needs either slackRelay.enabled=true or alerting.webhookBaseURL" }}
{{- end }}
{{- end }}
