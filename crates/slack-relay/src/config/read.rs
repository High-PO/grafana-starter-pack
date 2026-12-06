//! Typed readers for single variables. Each one either returns a valid value or an error that
//! names the variable; none of them guess.

use std::net::SocketAddr;
use std::str::FromStr;

use super::{EnvSource, Secret, SecretKind};
use crate::error::ConfigError;

/// Secrets are short; a larger file is a misconfiguration.
const MAX_SECRET_FILE_BYTES: u64 = 4096;

pub(super) fn optional(env: &impl EnvSource, name: &'static str) -> Result<Option<String>, ConfigError> {
    match env.get(name) {
        Ok(Some(v)) if v.is_empty() => Err(ConfigError::Invalid {
            name,
            reason: "is set but empty",
        }),
        Ok(v) => Ok(v),
        Err(()) => Err(ConfigError::Invalid {
            name,
            reason: "is not valid UTF-8",
        }),
    }
}

pub(super) fn required(env: &impl EnvSource, name: &'static str) -> Result<String, ConfigError> {
    optional(env, name)?.ok_or(ConfigError::Missing(name))
}

pub(super) fn socket_addr(
    env: &impl EnvSource,
    name: &'static str,
    default: &str,
) -> Result<SocketAddr, ConfigError> {
    let raw = optional(env, name)?.unwrap_or_else(|| default.to_owned());
    SocketAddr::from_str(&raw).map_err(|_| ConfigError::Invalid {
        name,
        reason: "must be ip:port",
    })
}

/// An unsigned integer within `min..=max`. Only ASCII digits are accepted (no sign, no spaces).
pub(super) fn bounded(
    env: &impl EnvSource,
    name: &'static str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, ConfigError> {
    let Some(raw) = optional(env, name)? else {
        return Ok(default);
    };
    if raw.len() > 20 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ConfigError::Invalid {
            name,
            reason: "must be a decimal integer",
        });
    }
    let value = raw.parse::<u64>().map_err(|_| ConfigError::Invalid {
        name,
        reason: "is out of range",
    })?;
    if !(min..=max).contains(&value) {
        return Err(ConfigError::OutOfRange { name, min, max });
    }
    Ok(value)
}

/// One of a fixed set of words.
pub(super) fn choice<T>(
    env: &impl EnvSource,
    name: &'static str,
    default: T,
    parse: fn(&str) -> Option<T>,
) -> Result<T, ConfigError> {
    match optional(env, name)? {
        None => Ok(default),
        Some(raw) => parse(&raw).ok_or(ConfigError::Invalid {
            name,
            reason: "is not one of the allowed values",
        }),
    }
}

/// A secret from `NAME` or `NAME_FILE` (exactly one of them).
pub(super) fn secret(
    env: &impl EnvSource,
    name: &'static str,
    kind: SecretKind,
) -> Result<Secret, ConfigError> {
    let file_var = kind.file_variable();
    let inline = optional(env, name)?;
    let path = optional(env, file_var)?;
    let bytes = match (inline, path) {
        (Some(_), Some(_)) => {
            return Err(ConfigError::Invalid {
                name,
                reason: "set either it or its _FILE variant, not both",
            });
        }
        (None, None) => return Err(ConfigError::Missing(name)),
        (Some(value), None) => value.into_bytes(),
        (None, Some(path)) => {
            let bytes = env
                .read_file(&path, MAX_SECRET_FILE_BYTES)
                .map_err(|_| ConfigError::Invalid {
                    name: file_var,
                    reason: "cannot be read",
                })?;
            if u64::try_from(bytes.len()).map_or(true, |n| n > MAX_SECRET_FILE_BYTES) {
                return Err(ConfigError::Invalid {
                    name: file_var,
                    reason: "is larger than 4 KiB",
                });
            }
            bytes
        }
    };
    Secret::new(kind, bytes).map_err(|reason| ConfigError::Invalid { name, reason })
}
