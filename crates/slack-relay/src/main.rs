//! slack-relay: receives HMAC-signed Grafana alert webhooks and posts each one to Slack as a single
//! Grafana-style message with the rendered panel graph inside it.
//!
//! Configuration: `RELAY_*` environment variables (see docs/slack-relay.md). Unknown variables,
//! out-of-range values and malformed secrets stop the process before it listens.

mod app;
mod auth;
mod clock;
mod config;
mod error;
mod grafana;
mod handler;
mod log;
mod message;
mod net;
mod panel;
mod server;
mod slack;
mod webhook;

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use crate::config::{Config, ProcessEnv};
use crate::log::Field;

fn fail(stage: &str, err: &dyn std::fmt::Display) -> ExitCode {
    let _ = writeln!(std::io::stderr().lock(), "slack-relay: {stage}: {err}");
    ExitCode::FAILURE
}

#[cfg(unix)]
async fn terminate() {
    use tokio::signal::unix::{SignalKind, signal};
    match signal(SignalKind::terminate()) {
        Ok(mut sig) => {
            let _ = sig.recv().await;
        }
        Err(_) => std::future::pending::<()>().await,
    }
}

#[cfg(not(unix))]
async fn terminate() {
    std::future::pending::<()>().await;
}

async fn shutdown_signal() {
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        () = terminate() => {},
    }
}

async fn run(cfg: Config) -> ExitCode {
    let listener = match tokio::net::TcpListener::bind(cfg.listen).await {
        Ok(l) => l,
        Err(err) => return fail("listen", &err),
    };
    let app = match app::App::new(cfg) {
        Ok(app) => Arc::new(app),
        Err(err) => return fail("init", &err),
    };
    let channels: Vec<&str> = app.cfg.channels.names().collect();
    app.log.info(
        "starting",
        &[
            ("listen", Field::Str(&app.cfg.listen.to_string())),
            ("channels", Field::Str(&channels.join(","))),
            (
                "graphs",
                Field::Bool(app.cfg.image_channel.is_some() && app.cfg.limits.max_images > 0),
            ),
        ],
    );
    server::serve(Arc::clone(&app), listener, shutdown_signal()).await;
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        return fail(
            "usage",
            &"slack-relay takes no arguments; configure it with RELAY_* variables",
        );
    }
    let cfg = match Config::load(&ProcessEnv) {
        Ok(cfg) => cfg,
        Err(err) => return fail("configuration", &err),
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => return fail("runtime", &err),
    };
    runtime.block_on(run(cfg))
}

#[cfg(test)]
mod tests;
