//! `POST /send/<channel>`: authenticate → parse → render and upload graphs → post.

use std::collections::HashSet;

use bytes::Bytes;
use http::HeaderMap;

use crate::app::App;
use crate::auth::Verifier;
use crate::config::{ChannelId, ChannelName, ImagePostFailure, RenderFailure};
use crate::error::{RequestError, UpstreamError};
use crate::grafana::{self, render::RenderCall};
use crate::log::Field;
use crate::message::{MessageParts, message};
use crate::panel::PanelRef;
use crate::slack::{FileId, PostOutcome, SlackApi, post_with_retry, upload_png};
use crate::webhook::{self, Notification, Status};

/// What was sent, for the access log.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sent {
    pub(crate) status: Status,
    pub(crate) alerts: usize,
    pub(crate) images: usize,
    pub(crate) attempts: u32,
}

fn slack_api(app: &App) -> SlackApi<'_> {
    SlackApi {
        client: &app.slack,
        endpoints: &app.cfg.endpoints,
        token: &app.cfg.slack_token,
    }
}

/// Distinct panels in alert order, at most `max`.
fn panels(n: &Notification, max: usize) -> Vec<PanelRef> {
    let mut seen = HashSet::new();
    n.alerts
        .iter()
        .filter_map(|a| a.panel.clone())
        .filter(|p| seen.insert(p.clone()))
        .take(max)
        .collect()
}

async fn graph(
    app: &App,
    panel: &PanelRef,
    index: usize,
    image_channel: &ChannelId,
) -> Result<FileId, UpstreamError> {
    let call = RenderCall {
        client: &app.grafana,
        base: &app.cfg.grafana_url,
        token: &app.cfg.grafana_token,
        settings: &app.cfg.render,
        max_bytes: app.cfg.limits.max_image_bytes,
    };
    let png = grafana::render(&call, panel).await?;
    let name = format!("graph-{}.png", index.saturating_add(1));
    upload_png(&slack_api(app), &name, png, image_channel).await
}

async fn graphs(app: &App, n: &Notification) -> Result<Vec<FileId>, RequestError> {
    let Some(image_channel) = app.cfg.image_channel.as_ref() else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    for (index, panel) in panels(n, app.cfg.limits.max_images).iter().enumerate() {
        match graph(app, panel, index, image_channel).await {
            Ok(id) => files.push(id),
            Err(err) if app.cfg.policies.render_failure == RenderFailure::Skip => app.log.warn(
                "graph_skipped",
                &[
                    ("kind", Field::Str(err.kind())),
                    ("reason", Field::Str(err.code())),
                    ("panel", Field::Num(panel.panel_id.into())),
                ],
            ),
            Err(err) => return Err(err.into()),
        }
    }
    Ok(files)
}

async fn post(
    app: &App,
    channel: &ChannelId,
    n: &Notification,
    files: &[FileId],
) -> Result<PostOutcome, UpstreamError> {
    let version = app.version.get(&app.grafana, &app.cfg.grafana_url).await;
    let body = message(&MessageParts {
        channel,
        notification: n,
        files,
        grafana_version: version.as_deref(),
        now: app.clock.now(),
    });
    post_with_retry(
        &slack_api(app),
        &body,
        app.cfg.limits.post_retry_attempts,
        app.cfg.limits.post_retry_delay,
    )
    .await
}

pub(crate) async fn send(
    app: &App,
    name: &ChannelName,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<Sent, RequestError> {
    let verifier = Verifier {
        secret: &app.cfg.hmac_secret,
        max_skew: app.cfg.limits.signature_max_skew,
        replay: &app.replay,
    };
    verifier.verify(headers, body, app.clock.now())?;
    let channel = app.cfg.channels.get(name).ok_or(RequestError::UnknownChannel)?;
    let rules = webhook::validate_rules(app.cfg.limits.max_alerts, &app.cfg.render);
    let n = webhook::parse(body, app.cfg.policies.unknown_fields, &rules)?;
    let mut files = graphs(app, &n).await?;
    let outcome = match post(app, channel, &n, &files).await {
        Ok(outcome) => outcome,
        Err(err)
            if !files.is_empty() && app.cfg.policies.image_post_failure == ImagePostFailure::TextOnly =>
        {
            app.log
                .warn("post_with_graphs_failed", &[("reason", Field::Str(err.code()))]);
            files.clear();
            post(app, channel, &n, &files).await?
        }
        Err(err) => return Err(err.into()),
    };
    Ok(Sent {
        status: n.status,
        alerts: n.alerts.len(),
        images: files.len(),
        attempts: outcome.attempts,
    })
}
