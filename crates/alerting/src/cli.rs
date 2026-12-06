//! Strict command-line parsing: every flag at most once, unknown flags and stray arguments
//! are errors, values must be valid UTF-8.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::settings::{self, Settings};

pub(crate) const USAGE: &str = "\
starter-alerting: generate Grafana alerting provisioning files

  --out <dir>                 alerting JSON output   (default ../../chart/files/alerting)
  --dashboards <dir>          snapshot dashboard     (default ../../chart/files/dashboards)
  --datasource-uid <uid>      Prometheus datasource  (default prometheus)
  --folder <title>            Grafana rule folder    (default \"Platform Alerts\")
  --node-exporter-job <job>   node-exporter job      (default node-exporter)
  --help                      print this text
";

/// What the user asked for.
#[derive(Debug)]
pub(crate) enum Command {
    Help,
    Generate(Settings),
}

#[derive(Debug, Default)]
struct Raw {
    out: Option<String>,
    dashboards: Option<String>,
    datasource_uid: Option<String>,
    folder: Option<String>,
    node_exporter_job: Option<String>,
}

pub(crate) fn parse<I>(args: I) -> Result<Command>
where
    I: IntoIterator<Item = OsString>,
{
    let mut raw = Raw::default();
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        let flag = to_utf8(arg)?;
        if flag == "--help" {
            return Ok(Command::Help);
        }
        let slot = slot_for(&mut raw, &flag)?;
        if slot.is_some() {
            return Err(Error::Usage(format!("{flag} given more than once")));
        }
        let value = iter
            .next()
            .ok_or_else(|| Error::Usage(format!("{flag} needs a value")))?;
        *slot = Some(to_utf8(value)?);
    }
    into_settings(raw).map(Command::Generate)
}

fn slot_for<'a>(raw: &'a mut Raw, flag: &str) -> Result<&'a mut Option<String>> {
    match flag {
        "--out" => Ok(&mut raw.out),
        "--dashboards" => Ok(&mut raw.dashboards),
        "--datasource-uid" => Ok(&mut raw.datasource_uid),
        "--folder" => Ok(&mut raw.folder),
        "--node-exporter-job" => Ok(&mut raw.node_exporter_job),
        other => Err(Error::Usage(format!("unknown argument {other:?}"))),
    }
}

fn to_utf8(arg: OsString) -> Result<String> {
    arg.into_string()
        .map_err(|_| Error::Usage("arguments must be valid UTF-8".to_owned()))
}

fn into_settings(raw: Raw) -> Result<Settings> {
    Settings::new(
        raw.datasource_uid
            .unwrap_or_else(|| settings::DEFAULT_DATASOURCE_UID.to_owned()),
        raw.folder.unwrap_or_else(|| settings::DEFAULT_FOLDER.to_owned()),
        raw.node_exporter_job
            .unwrap_or_else(|| settings::DEFAULT_NODE_EXPORTER_JOB.to_owned()),
        PathBuf::from(raw.out.unwrap_or_else(|| settings::DEFAULT_OUT_DIR.to_owned())),
        PathBuf::from(
            raw.dashboards
                .unwrap_or_else(|| settings::DEFAULT_DASHBOARDS_DIR.to_owned()),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Command> {
        parse(
            std::iter::once("bin")
                .chain(args.iter().copied())
                .map(OsString::from),
        )
    }

    #[test]
    fn defaults() {
        let Command::Generate(s) = run(&[]).unwrap() else {
            panic!("expected generate")
        };
        assert_eq!(s.datasource_uid(), "prometheus");
        assert_eq!(s.folder(), "Platform Alerts");
    }

    #[test]
    fn overrides() {
        let Command::Generate(s) = run(&["--datasource-uid", "mimir", "--folder", "Payments"]).unwrap()
        else {
            panic!("expected generate")
        };
        assert_eq!(s.datasource_uid(), "mimir");
        assert_eq!(s.folder(), "Payments");
    }

    #[test]
    fn help() {
        assert!(matches!(run(&["--help"]).unwrap(), Command::Help));
    }

    #[test]
    fn rejects() {
        assert!(run(&["--nope"]).is_err());
        assert!(run(&["--folder"]).is_err());
        assert!(run(&["--folder", "a", "--folder", "b"]).is_err());
        assert!(run(&["stray"]).is_err());
        assert!(run(&["--datasource-uid", "bad uid"]).is_err());
    }
}
