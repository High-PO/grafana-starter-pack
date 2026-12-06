use serde_json::{Value, json};

use super::{escape, footer, truncate};
use crate::config::ChannelId;
use crate::slack::FileId;
use crate::webhook::{Notification, Status};

/// Grafana's notification colors.
const COLOR_FIRING: &str = "#D63232";
const COLOR_RESOLVED: &str = "#36a64f";
/// Block Kit section text limit is 3000 characters.
const MAX_SECTION_CHARS: usize = 2900;
const MAX_TITLE_CHARS: usize = 250;
const MAX_ALT_CHARS: usize = 200;

#[derive(Debug)]
pub(crate) struct MessageParts<'a> {
    pub(crate) channel: &'a ChannelId,
    pub(crate) notification: &'a Notification,
    pub(crate) files: &'a [FileId],
    pub(crate) grafana_version: Option<&'a str>,
    pub(crate) now: u64,
}

fn section(text: &str) -> Value {
    json!({ "type": "section", "text": { "type": "mrkdwn", "text": text } })
}

fn title_text(n: &Notification) -> String {
    let title = if n.title.is_empty() {
        "Grafana alert"
    } else {
        n.title.as_str()
    };
    let label = truncate::escaped(&escape::link_label(title), MAX_TITLE_CHARS);
    match n.alerts.first().and_then(|a| a.generator_url.as_deref()) {
        Some(url) => format!("*<{url}|{label}>*"),
        None => format!("*{label}*"),
    }
}

fn image(file: &FileId, n: &Notification, index: usize) -> Value {
    let alt = truncate::escaped(
        &format!("{} graph {}", n.title, index.saturating_add(1)),
        MAX_ALT_CHARS,
    );
    json!({ "type": "image", "slack_file": { "id": file.as_str() }, "alt_text": alt })
}

/// The full `chat.postMessage` body.
pub(crate) fn message(parts: &MessageParts<'_>) -> Value {
    let n = parts.notification;
    let mut blocks = vec![section(&title_text(n))];
    if !n.message.is_empty() {
        blocks.push(section(&truncate::escaped(
            &escape::text(&n.message),
            MAX_SECTION_CHARS,
        )));
    }
    blocks.extend(parts.files.iter().enumerate().map(|(i, f)| image(f, n, i)));
    blocks.push(footer::block(parts.grafana_version, parts.now));
    let color = match n.status {
        Status::Firing => COLOR_FIRING,
        Status::Resolved => COLOR_RESOLVED,
    };
    json!({
        "channel": parts.channel.as_str(),
        "attachments": [{ "color": color, "fallback": truncate::escaped(&n.title, MAX_TITLE_CHARS), "blocks": blocks }],
        "unfurl_links": false,
        "unfurl_media": false,
        "link_names": false
    })
}
