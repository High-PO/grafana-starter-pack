//! Every way generation can fail. Nothing is skipped silently.

use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub(crate) enum Error {
    /// Bad command line.
    Usage(String),
    /// A setting failed validation.
    InvalidSetting {
        name: &'static str,
        reason: &'static str,
    },
    /// A rule declaration failed validation.
    InvalidRule {
        uid: String,
        reason: String,
    },
    /// Two rules share a uid.
    DuplicateUid(String),
    /// Two rules share a title (snapshot panels are matched by title).
    DuplicateTitle(String),
    /// Two snapshot panels hash to the same id.
    DuplicatePanelId {
        id: u32,
        first: String,
        second: String,
    },
    /// A notification policy routes to a contact point that does not exist.
    UnknownReceiver(String),
    /// A `$` that Grafana would expand as an environment variable.
    ForbiddenDollar {
        file: String,
    },
    /// Integer arithmetic left its range.
    Overflow(&'static str),
    /// The output location is not a plain directory.
    UnsafeOutput(PathBuf),
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Json(serde_json::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) => write!(f, "usage: {msg}"),
            Self::InvalidSetting { name, reason } => write!(f, "invalid {name}: {reason}"),
            Self::InvalidRule { uid, reason } => write!(f, "rule {uid}: {reason}"),
            Self::DuplicateUid(uid) => write!(f, "duplicate rule uid {uid}"),
            Self::DuplicateTitle(title) => write!(f, "duplicate rule title {title}"),
            Self::DuplicatePanelId { id, first, second } => {
                write!(f, "snapshot panel id {id} is used by {first} and {second}")
            }
            Self::UnknownReceiver(name) => write!(f, "policy routes to unknown contact point {name}"),
            Self::ForbiddenDollar { file } => {
                write!(
                    f,
                    "{file}: contains `$` (Grafana expands it as an environment variable)"
                )
            }
            Self::Overflow(what) => write!(f, "integer overflow while computing {what}"),
            Self::UnsafeOutput(path) => write!(f, "{} is not a plain directory", path.display()),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Json(err) => write!(f, "json: {err}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

pub(crate) type Result<T> = std::result::Result<T, Error>;
