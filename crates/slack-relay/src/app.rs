//! Shared state for all requests.

use std::sync::Arc;

use crate::auth::ReplayGuard;
use crate::clock::{Clock, SystemClock};
use crate::config::Config;
use crate::error::ConfigError;
use crate::grafana::VersionCache;
use crate::log::Logger;
use crate::net::{Outbound, Scheme};

#[derive(Debug)]
pub(crate) struct App {
    pub(crate) cfg: Config,
    /// Grafana is usually reached in-cluster over plain HTTP.
    pub(crate) grafana: Outbound,
    /// Slack: HTTPS only (except in tests, where the fakes are local).
    pub(crate) slack: Outbound,
    pub(crate) replay: ReplayGuard,
    pub(crate) version: VersionCache,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) log: Logger,
}

impl App {
    pub(crate) fn new(cfg: Config) -> Result<Self, ConfigError> {
        Self::with_clock(cfg, Arc::new(SystemClock))
    }

    pub(crate) fn with_clock(cfg: Config, clock: Arc<dyn Clock>) -> Result<Self, ConfigError> {
        let slack_scheme = if cfg.endpoints.upload_requires_https {
            Scheme::HttpsOnly
        } else {
            Scheme::HttpOrHttps
        };
        Ok(Self {
            grafana: Outbound::new(Scheme::HttpOrHttps, cfg.limits.upstream_timeout)?,
            slack: Outbound::new(slack_scheme, cfg.limits.upstream_timeout)?,
            replay: ReplayGuard::new(cfg.limits.replay_cache_size),
            version: VersionCache::default(),
            log: Logger::new(cfg.log_level),
            clock,
            cfg,
        })
    }
}
