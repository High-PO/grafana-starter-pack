//! Error types. Messages are fixed strings: request data and secrets never end up in an error,
//! a log line or a response body.

use std::fmt;

use http::StatusCode;

#[derive(Debug)]
pub(crate) enum ConfigError {
    Missing(&'static str),
    Invalid {
        name: &'static str,
        reason: &'static str,
    },
    OutOfRange {
        name: &'static str,
        min: u64,
        max: u64,
    },
    UnknownVariable(String),
    BadChannelVariable(String),
    Internal(&'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is required"),
            Self::Invalid { name, reason } => write!(f, "{name} {reason}"),
            Self::OutOfRange { name, min, max } => write!(f, "{name} must be between {min} and {max}"),
            Self::UnknownVariable(name) => write!(f, "unknown variable {name} (typo?)"),
            Self::BadChannelVariable(name) => {
                write!(
                    f,
                    "{name}: channel variables are RELAY_CHANNEL_<UPPER_CASE_NAME>=<channel id>"
                )
            }
            Self::Internal(what) => write!(f, "internal error: {what}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// A failed call to Grafana or Slack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UpstreamError {
    /// Could not connect / TLS / protocol error.
    Transport(&'static str),
    /// No answer within the upstream timeout.
    Timeout(&'static str),
    /// The answer violated our expectations (status, content type, size, format).
    Unexpected(&'static str),
    /// Slack answered `ok: false` with this (sanitised) error code.
    Slack(String),
}

impl UpstreamError {
    pub(crate) fn code(&self) -> &str {
        match self {
            Self::Transport(what) | Self::Timeout(what) | Self::Unexpected(what) => what,
            Self::Slack(code) => code,
        }
    }

    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Transport(_) => "transport",
            Self::Timeout(_) => "timeout",
            Self::Unexpected(_) => "unexpected",
            Self::Slack(_) => "slack",
        }
    }
}

/// Why a request was not handled. Maps to exactly one HTTP status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RequestError {
    NotFound,
    MethodNotAllowed(&'static str),
    BadRequest(&'static str),
    Unauthorized(&'static str),
    PayloadTooLarge,
    UnsupportedMediaType,
    UnknownChannel,
    Busy(&'static str),
    Deadline,
    Upstream(UpstreamError),
}

impl RequestError {
    pub(crate) const fn status(&self) -> StatusCode {
        match self {
            Self::NotFound | Self::UnknownChannel => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed(_) => StatusCode::METHOD_NOT_ALLOWED,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::Busy(_) | Self::Deadline => StatusCode::SERVICE_UNAVAILABLE,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
        }
    }

    /// Short machine-readable reason for logs. Never contains request data.
    pub(crate) fn reason(&self) -> &str {
        match self {
            Self::NotFound => "not_found",
            Self::MethodNotAllowed(_) => "method_not_allowed",
            Self::BadRequest(r) | Self::Unauthorized(r) | Self::Busy(r) => r,
            Self::PayloadTooLarge => "payload_too_large",
            Self::UnsupportedMediaType => "unsupported_media_type",
            Self::UnknownChannel => "unknown_channel",
            Self::Deadline => "deadline_exceeded",
            Self::Upstream(e) => e.code(),
        }
    }
}

impl From<UpstreamError> for RequestError {
    fn from(err: UpstreamError) -> Self {
        Self::Upstream(err)
    }
}
