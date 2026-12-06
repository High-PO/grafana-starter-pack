//! starter-alerting: generates Grafana alerting file-provisioning JSON (rules, contact points,
//! notification policy, templates) and the alert snapshot dashboard for the Helm chart.
//!
//! ```text
//! cargo run -p starter-alerting                       # from crates/alerting
//! cargo run -p starter-alerting -- --datasource-uid mimir --folder "Payments Alerts"
//! ```

mod build;
mod check;
mod cli;
mod crc32;
mod error;
mod model;
mod notification;
mod output;
mod provisioning;
mod rules;
mod settings;
mod snapshot;
mod text;

use std::io::Write;
use std::process::ExitCode;

use error::Result;

fn generate(settings: &settings::Settings) -> Result<Vec<std::path::PathBuf>> {
    let bundle = build::build(settings)?;
    check::all(&bundle)?;
    output::write(&bundle, settings.out_dir(), settings.dashboards_dir())
}

fn run(out: &mut impl Write) -> Result<()> {
    match cli::parse(std::env::args_os())? {
        cli::Command::Help => {
            let _ = out.write_all(cli::USAGE.as_bytes());
        }
        cli::Command::Generate(settings) => {
            for path in generate(&settings)? {
                let _ = writeln!(out, "generated {}", path.display());
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    match run(&mut stdout) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(std::io::stderr().lock(), "error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
