//! Behaviour switches. Each has exactly two documented values.

use super::EnvSource;
use super::read::choice;
use crate::error::ConfigError;

/// A webhook field the relay does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnknownFields {
    /// Reject the request (default). Safe, but a Grafana upgrade that adds a field needs a relay release.
    Reject,
    /// Ignore the field.
    Ignore,
}

/// A panel that cannot be rendered or uploaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RenderFailure {
    /// Send the alert without that graph (default).
    Skip,
    /// Fail the request; Grafana retries.
    Fail,
}

/// Slack rejects the message with graphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImagePostFailure {
    /// Send the same message without graphs (default).
    TextOnly,
    /// Fail the request; Grafana retries.
    Fail,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Policies {
    pub(crate) unknown_fields: UnknownFields,
    pub(crate) render_failure: RenderFailure,
    pub(crate) image_post_failure: ImagePostFailure,
}

impl Policies {
    pub(super) fn from_env(env: &impl EnvSource) -> Result<Self, ConfigError> {
        Ok(Self {
            unknown_fields: choice(env, "RELAY_UNKNOWN_FIELDS", UnknownFields::Reject, |v| match v {
                "reject" => Some(UnknownFields::Reject),
                "ignore" => Some(UnknownFields::Ignore),
                _ => None,
            })?,
            render_failure: choice(env, "RELAY_ON_RENDER_FAILURE", RenderFailure::Skip, |v| match v {
                "skip" => Some(RenderFailure::Skip),
                "fail" => Some(RenderFailure::Fail),
                _ => None,
            })?,
            image_post_failure: choice(
                env,
                "RELAY_ON_IMAGE_POST_FAILURE",
                ImagePostFailure::TextOnly,
                |v| match v {
                    "text-only" => Some(ImagePostFailure::TextOnly),
                    "fail" => Some(ImagePostFailure::Fail),
                    _ => None,
                },
            )?,
        })
    }
}
