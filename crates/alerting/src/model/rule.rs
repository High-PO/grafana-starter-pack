//! One alert rule: `A: PromQL (instant) → B: threshold(A <op> value) → condition B`.
//!
//! The PromQL returns a value and B compares it, so every series becomes its own alert
//! instance and `(index .Values "A").Value` is available to templates.
//!
//! Annotations must not contain `$`: Grafana expands `$NAME` in provisioning files as an
//! environment variable, so `{{ $labels.x }}` silently becomes `{{ .x }}`. Use
//! `{{ .Labels.x }}` instead. [`RuleSpec::validate`] enforces it.

use std::collections::BTreeMap;

use super::{Op, Severity, Unit};
use crate::error::{Error, Result};
use crate::text;

/// Whether the rule's graph is attached to the notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Snapshot {
    Attach,
    Skip,
}

#[derive(Debug, Clone)]
pub(crate) struct RuleSpec {
    pub(crate) uid: &'static str,
    pub(crate) title: &'static str,
    pub(crate) expr: String,
    pub(crate) op: Op,
    pub(crate) threshold: f64,
    pub(crate) for_duration: &'static str,
    pub(crate) severity: Severity,
    pub(crate) summary: &'static str,
    pub(crate) description: Option<&'static str>,
    pub(crate) runbook_url: Option<&'static str>,
    pub(crate) labels: BTreeMap<&'static str, &'static str>,
    /// A vanishing series (or a failing query) is itself the incident.
    pub(crate) alert_on_no_data: bool,
    pub(crate) unit: Unit,
    pub(crate) snapshot: Snapshot,
}

impl RuleSpec {
    /// The required parts; optional parts are set with the `with_*` methods.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        uid: &'static str,
        title: &'static str,
        expr: impl Into<String>,
        op: Op,
        threshold: f64,
        for_duration: &'static str,
        severity: Severity,
        summary: &'static str,
    ) -> Self {
        Self {
            uid,
            title,
            expr: expr.into(),
            op,
            threshold,
            for_duration,
            severity,
            summary,
            description: None,
            runbook_url: None,
            labels: BTreeMap::new(),
            alert_on_no_data: false,
            unit: Unit::Short,
            snapshot: Snapshot::Attach,
        }
    }

    pub(crate) fn with_description(mut self, text: &'static str) -> Self {
        self.description = Some(text);
        self
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn with_runbook(mut self, url: &'static str) -> Self {
        self.runbook_url = Some(url);
        self
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn with_label(mut self, name: &'static str, value: &'static str) -> Self {
        let _previous = self.labels.insert(name, value);
        self
    }

    pub(crate) fn with_unit(mut self, unit: Unit) -> Self {
        self.unit = unit;
        self
    }

    pub(crate) fn alert_on_no_data(mut self) -> Self {
        self.alert_on_no_data = true;
        self
    }

    pub(crate) fn without_snapshot(mut self) -> Self {
        self.snapshot = Snapshot::Skip;
        self
    }

    /// Rejects anything Grafana would accept but misbehave on.
    pub(crate) fn validate(&self) -> Result<()> {
        let fail = |reason: &str| {
            Err(Error::InvalidRule {
                uid: self.uid.to_owned(),
                reason: reason.to_owned(),
            })
        };
        if !text::is_uid(self.uid) {
            return fail("uid must be 1-40 of [A-Za-z0-9_-]");
        }
        if self.title.is_empty() || !self.title.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return fail("title must be non-empty ASCII alphanumerics (it is the alertname)");
        }
        if self.expr.trim().is_empty() {
            return fail("expr is empty");
        }
        if !self.threshold.is_finite() {
            return fail("threshold must be a finite number");
        }
        if !text::is_duration(self.for_duration) {
            return fail("for must look like 0s / 5m / 24h");
        }
        if self.summary.trim().is_empty() {
            return fail("summary is empty");
        }
        let texts = [Some(self.summary), self.description, self.runbook_url];
        if texts.iter().flatten().any(|t| t.contains('$')) {
            return fail("annotations must not contain `$` (use .Labels / .Values)");
        }
        if let Some(url) = self.runbook_url
            && (!url.starts_with("https://")
                || url
                    .chars()
                    .any(|c| c.is_whitespace() || matches!(c, '<' | '>' | '|')))
        {
            return fail("runbook must be an https URL without spaces or < > |");
        }
        for (name, value) in &self.labels {
            if !text::is_label_name(name) || matches!(*name, "severity" | "alertname" | "grafana_folder") {
                return fail("label names must be valid and not reserved");
            }
            if value.is_empty() || value.contains('$') || value.chars().any(char::is_control) {
                return fail("label values must be non-empty without `$` or control characters");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> RuleSpec {
        RuleSpec::new("x-rule", "XRule", "up", Op::Lt, 1.0, "5m", Severity::Warning, "s")
    }

    #[test]
    fn valid() {
        base()
            .with_label("team", "payments")
            .with_runbook("https://r.example/x")
            .validate()
            .unwrap();
    }

    #[test]
    fn invalid() {
        let mut r = base();
        r.uid = "bad uid";
        assert!(r.validate().is_err());
        assert!(
            RuleSpec {
                title: "Bad-Title",
                ..base()
            }
            .validate()
            .is_err()
        );
        assert!(
            RuleSpec {
                threshold: f64::NAN,
                ..base()
            }
            .validate()
            .is_err()
        );
        assert!(
            RuleSpec {
                for_duration: "5 minutes",
                ..base()
            }
            .validate()
            .is_err()
        );
        assert!(
            RuleSpec {
                summary: "{{ $labels.x }}",
                ..base()
            }
            .validate()
            .is_err()
        );
        assert!(base().with_runbook("http://insecure").validate().is_err());
        assert!(base().with_label("severity", "x").validate().is_err());
        assert!(base().with_label("team", "").validate().is_err());
    }
}
