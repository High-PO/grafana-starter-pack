//! Configuration from `RELAY_*` environment variables, validated once at start-up.
//!
//! Strict by design: an unknown `RELAY_*` variable (a typo), a value outside its range, or a
//! secret given both inline and as a file stops the process before it listens.

mod channels;
mod grafana;
mod known;
mod limits;
mod policy;
mod read;
mod render;
mod secret;
mod source;

pub(crate) use channels::{ChannelId, ChannelName, Channels};
pub(crate) use grafana::GrafanaUrl;
pub(crate) use limits::Limits;
pub(crate) use policy::{ImagePostFailure, Policies, RenderFailure, UnknownFields};
pub(crate) use render::{DashboardUid, RenderSettings};
pub(crate) use secret::{Secret, SecretKind};
pub(crate) use source::{EnvSource, ProcessEnv};

use std::net::SocketAddr;

use crate::error::ConfigError;
use crate::log::Level;

/// Everything the relay needs, validated.
#[derive(Debug)]
pub(crate) struct Config {
    pub(crate) listen: SocketAddr,
    pub(crate) grafana_url: GrafanaUrl,
    pub(crate) grafana_token: Secret,
    pub(crate) slack_token: Secret,
    pub(crate) hmac_secret: Secret,
    pub(crate) channels: Channels,
    pub(crate) image_channel: Option<ChannelId>,
    pub(crate) render: RenderSettings,
    pub(crate) limits: Limits,
    pub(crate) policies: Policies,
    pub(crate) log_level: Level,
    /// Fixed in production; tests point these at local fakes.
    pub(crate) endpoints: Endpoints,
}

/// Slack endpoints. Not configurable from the environment.
#[derive(Debug, Clone)]
pub(crate) struct Endpoints {
    pub(crate) slack_api: url::Url,
    pub(crate) upload_host: String,
    pub(crate) upload_requires_https: bool,
}

impl Endpoints {
    pub(crate) fn production() -> Result<Self, ConfigError> {
        let slack_api =
            url::Url::parse("https://slack.com/api/").map_err(|_| ConfigError::Internal("slack api url"))?;
        Ok(Self {
            slack_api,
            upload_host: "files.slack.com".to_owned(),
            upload_requires_https: true,
        })
    }
}

impl Config {
    pub(crate) fn load(env: &impl EnvSource) -> Result<Self, ConfigError> {
        known::reject_unknown(env)?;
        Ok(Self {
            listen: read::socket_addr(env, "RELAY_LISTEN_ADDR", "0.0.0.0:8080")?,
            grafana_url: GrafanaUrl::parse(&read::required(env, "RELAY_GRAFANA_URL")?)?,
            grafana_token: read::secret(env, "RELAY_GRAFANA_TOKEN", SecretKind::GrafanaToken)?,
            slack_token: read::secret(env, "RELAY_SLACK_BOT_TOKEN", SecretKind::SlackBotToken)?,
            hmac_secret: read::secret(env, "RELAY_HMAC_SECRET", SecretKind::HmacSecret)?,
            channels: Channels::from_env(env)?,
            image_channel: read::optional(env, "RELAY_IMAGE_CHANNEL")?
                .map(|v| ChannelId::parse("RELAY_IMAGE_CHANNEL", &v))
                .transpose()?,
            render: RenderSettings::from_env(env)?,
            limits: Limits::from_env(env)?,
            policies: Policies::from_env(env)?,
            log_level: read::choice(env, "RELAY_LOG_LEVEL", Level::Info, Level::parse)?,
            endpoints: Endpoints::production()?,
        })
    }
}

#[cfg(test)]
pub(crate) mod testing;
