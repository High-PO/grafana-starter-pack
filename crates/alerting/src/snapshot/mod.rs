//! "Alert Snapshots" dashboard: one panel per rule plotting the rule's own query for every
//! series plus the threshold line. Rules point at their panel through the `__dashboardUid__` /
//! `__panelId__` annotations; Grafana passes it to the webhook as `panelURL`, and the relay
//! renders it. Existing dashboards would render with their *default* variable values (one node,
//! one namespace) and show the wrong target.

mod dashboard;
mod panel;
mod panel_id;

pub(crate) use dashboard::dashboard;
pub(crate) use panel::PanelSource;
pub(crate) use panel_id::panel_id;

pub(crate) const DASHBOARD_UID: &str = "alert-snapshots";
