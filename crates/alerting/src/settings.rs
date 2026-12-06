//! Installation-specific settings, validated once at start-up.

use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::text;

/// Validated settings. Construct with [`Settings::new`] only.
#[derive(Debug, Clone)]
pub(crate) struct Settings {
    datasource_uid: String,
    folder: String,
    node_exporter_job: String,
    out_dir: PathBuf,
    dashboards_dir: PathBuf,
}

pub(crate) const DEFAULT_DATASOURCE_UID: &str = "prometheus";
pub(crate) const DEFAULT_FOLDER: &str = "Platform Alerts";
pub(crate) const DEFAULT_NODE_EXPORTER_JOB: &str = "node-exporter";
pub(crate) const DEFAULT_OUT_DIR: &str = "../../chart/files/alerting";
pub(crate) const DEFAULT_DASHBOARDS_DIR: &str = "../../chart/files/dashboards";

impl Settings {
    pub(crate) fn new(
        datasource_uid: String,
        folder: String,
        node_exporter_job: String,
        out_dir: PathBuf,
        dashboards_dir: PathBuf,
    ) -> Result<Self> {
        if !text::is_uid(&datasource_uid) {
            return Err(Error::InvalidSetting {
                name: "datasource-uid",
                reason: "must be 1-40 of [A-Za-z0-9_-]",
            });
        }
        if !text::is_folder_title(&folder) {
            return Err(Error::InvalidSetting {
                name: "folder",
                reason: "must be 1-100 printable characters without / \\ $ or surrounding spaces",
            });
        }
        if !text::is_label_value(&node_exporter_job) {
            return Err(Error::InvalidSetting {
                name: "node-exporter-job",
                reason: "must be 1-128 of [A-Za-z0-9_.:/-]",
            });
        }
        if out_dir == dashboards_dir {
            return Err(Error::InvalidSetting {
                name: "dashboards",
                reason: "must differ from --out (the alerts sidecar would load the dashboard)",
            });
        }
        Ok(Self {
            datasource_uid,
            folder,
            node_exporter_job,
            out_dir,
            dashboards_dir,
        })
    }

    pub(crate) fn datasource_uid(&self) -> &str {
        &self.datasource_uid
    }

    pub(crate) fn folder(&self) -> &str {
        &self.folder
    }

    pub(crate) fn node_exporter_job(&self) -> &str {
        &self.node_exporter_job
    }

    pub(crate) fn out_dir(&self) -> &PathBuf {
        &self.out_dir
    }

    pub(crate) fn dashboards_dir(&self) -> &PathBuf {
        &self.dashboards_dir
    }
}

#[cfg(test)]
pub(crate) fn defaults() -> Settings {
    Settings::new(
        DEFAULT_DATASOURCE_UID.to_owned(),
        DEFAULT_FOLDER.to_owned(),
        DEFAULT_NODE_EXPORTER_JOB.to_owned(),
        PathBuf::from("out/a"),
        PathBuf::from("out/d"),
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_new(uid: &str, folder: &str, job: &str, out: &str, dash: &str) -> Result<Settings> {
        Settings::new(uid.into(), folder.into(), job.into(), out.into(), dash.into())
    }

    #[test]
    fn accepts_defaults() {
        assert!(try_new("prometheus", "Platform Alerts", "node-exporter", "a", "d").is_ok());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(try_new("bad uid", "F", "j", "a", "d").is_err());
        assert!(try_new("u", "a/b", "j", "a", "d").is_err());
        assert!(try_new("u", "F", "x\"}or{", "a", "d").is_err());
        assert!(try_new("u", "F", "j", "same", "same").is_err());
    }
}
