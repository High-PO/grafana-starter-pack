//! Field names of grafana/alerting `webhookMessage` / `ExtendedData` / `ExtendedAlert`.

pub(super) const TOP_LEVEL: &[&str] = &[
    "receiver",
    "status",
    "alerts",
    "groupLabels",
    "commonLabels",
    "commonAnnotations",
    "externalURL",
    "appVersion",
    "version",
    "groupKey",
    "truncatedAlerts",
    "orgId",
    "title",
    "state",
    "message",
];

pub(super) const ALERT: &[&str] = &[
    "status",
    "labels",
    "annotations",
    "startsAt",
    "endsAt",
    "generatorURL",
    "fingerprint",
    "silenceURL",
    "dashboardURL",
    "panelURL",
    "ruleUID",
    "values",
    "valueString",
    "imageURL",
    "embeddedImage",
    "orgId",
    "enrichments",
];
