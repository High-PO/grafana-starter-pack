//! Every `RELAY_*` variable the relay understands. Anything else with that prefix is a typo or
//! leftover and stops start-up.

use super::EnvSource;
use super::channels::CHANNEL_PREFIX;
use crate::error::ConfigError;

const KNOWN: &[&str] = &[
    "RELAY_LISTEN_ADDR",
    "RELAY_GRAFANA_URL",
    "RELAY_GRAFANA_TOKEN",
    "RELAY_GRAFANA_TOKEN_FILE",
    "RELAY_SLACK_BOT_TOKEN",
    "RELAY_SLACK_BOT_TOKEN_FILE",
    "RELAY_HMAC_SECRET",
    "RELAY_HMAC_SECRET_FILE",
    "RELAY_IMAGE_CHANNEL",
    "RELAY_RENDER_TZ",
    "RELAY_RENDER_FROM",
    "RELAY_RENDER_WIDTH",
    "RELAY_RENDER_HEIGHT",
    "RELAY_RENDER_THEME",
    "RELAY_RENDER_DASHBOARDS",
    "RELAY_MAX_IMAGES",
    "RELAY_MAX_ALERTS",
    "RELAY_MAX_BODY_BYTES",
    "RELAY_MAX_IMAGE_BYTES",
    "RELAY_MAX_CONNECTIONS",
    "RELAY_HEADER_READ_TIMEOUT_SECONDS",
    "RELAY_REQUEST_DEADLINE_SECONDS",
    "RELAY_UPSTREAM_TIMEOUT_SECONDS",
    "RELAY_SIGNATURE_MAX_SKEW_SECONDS",
    "RELAY_REPLAY_CACHE_SIZE",
    "RELAY_POST_RETRY_ATTEMPTS",
    "RELAY_POST_RETRY_DELAY_MS",
    "RELAY_UNKNOWN_FIELDS",
    "RELAY_ON_RENDER_FAILURE",
    "RELAY_ON_IMAGE_POST_FAILURE",
    "RELAY_LOG_LEVEL",
];

pub(super) fn reject_unknown(env: &impl EnvSource) -> Result<(), ConfigError> {
    for name in env.names() {
        let Some(name) = name else { continue };
        if !name.starts_with("RELAY_") || KNOWN.contains(&name.as_str()) || name.starts_with(CHANNEL_PREFIX) {
            continue;
        }
        return Err(ConfigError::UnknownVariable(name));
    }
    Ok(())
}
