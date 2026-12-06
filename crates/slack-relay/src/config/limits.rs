//! Resource bounds. Every value has a hard minimum and maximum.

use std::time::Duration;

use super::EnvSource;
use super::read::bounded;
use crate::error::ConfigError;

#[derive(Debug, Clone)]
pub(crate) struct Limits {
    pub(crate) max_images: usize,
    pub(crate) max_alerts: usize,
    pub(crate) max_body_bytes: usize,
    pub(crate) max_image_bytes: usize,
    pub(crate) max_connections: usize,
    pub(crate) header_read_timeout: Duration,
    /// Whole request, kept short so Grafana gets an answer (and retries on 5xx).
    pub(crate) request_deadline: Duration,
    /// Each call to Grafana or Slack.
    pub(crate) upstream_timeout: Duration,
    pub(crate) signature_max_skew: Duration,
    pub(crate) replay_cache_size: usize,
    pub(crate) post_retry_attempts: u32,
    pub(crate) post_retry_delay: Duration,
}

fn usize_of(v: u64, name: &'static str) -> Result<usize, ConfigError> {
    usize::try_from(v).map_err(|_| ConfigError::Invalid {
        name,
        reason: "is out of range",
    })
}

fn u32_of(v: u64, name: &'static str) -> Result<u32, ConfigError> {
    u32::try_from(v).map_err(|_| ConfigError::Invalid {
        name,
        reason: "is out of range",
    })
}

impl Limits {
    pub(super) fn from_env(env: &impl EnvSource) -> Result<Self, ConfigError> {
        let n = |name, default, min, max| bounded(env, name, default, min, max);
        Ok(Self {
            max_images: usize_of(n("RELAY_MAX_IMAGES", 4, 0, 10)?, "RELAY_MAX_IMAGES")?,
            max_alerts: usize_of(n("RELAY_MAX_ALERTS", 100, 1, 1000)?, "RELAY_MAX_ALERTS")?,
            max_body_bytes: usize_of(
                n("RELAY_MAX_BODY_BYTES", 1 << 20, 4096, 8 << 20)?,
                "RELAY_MAX_BODY_BYTES",
            )?,
            max_image_bytes: usize_of(
                n("RELAY_MAX_IMAGE_BYTES", 10 << 20, 1024, 32 << 20)?,
                "RELAY_MAX_IMAGE_BYTES",
            )?,
            max_connections: usize_of(n("RELAY_MAX_CONNECTIONS", 64, 1, 1024)?, "RELAY_MAX_CONNECTIONS")?,
            header_read_timeout: Duration::from_secs(n("RELAY_HEADER_READ_TIMEOUT_SECONDS", 10, 1, 60)?),
            request_deadline: Duration::from_secs(n("RELAY_REQUEST_DEADLINE_SECONDS", 25, 5, 120)?),
            upstream_timeout: Duration::from_secs(n("RELAY_UPSTREAM_TIMEOUT_SECONDS", 15, 1, 60)?),
            signature_max_skew: Duration::from_secs(n("RELAY_SIGNATURE_MAX_SKEW_SECONDS", 300, 10, 900)?),
            replay_cache_size: usize_of(
                n("RELAY_REPLAY_CACHE_SIZE", 4096, 16, 65536)?,
                "RELAY_REPLAY_CACHE_SIZE",
            )?,
            post_retry_attempts: u32_of(
                n("RELAY_POST_RETRY_ATTEMPTS", 8, 1, 20)?,
                "RELAY_POST_RETRY_ATTEMPTS",
            )?,
            post_retry_delay: Duration::from_millis(n("RELAY_POST_RETRY_DELAY_MS", 2000, 100, 10_000)?),
        })
    }
}
