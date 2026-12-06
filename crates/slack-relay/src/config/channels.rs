//! `RELAY_CHANNEL_<NAME>=<Slack channel ID>` → route `POST /send/<name>`.
//! `<NAME>` is upper-case with `_`; the route name is lower-case with `-`
//! (`RELAY_CHANNEL_TEAM_PAYMENTS` → `/send/team-payments`).

use std::collections::BTreeMap;

use super::EnvSource;
use crate::error::ConfigError;

pub(super) const CHANNEL_PREFIX: &str = "RELAY_CHANNEL_";
const MAX_CHANNELS: usize = 64;

/// Route name: 1-32 of `[a-z0-9-]`, not starting or ending with `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ChannelName(String);

impl ChannelName {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        let ok = (1..=32).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !raw.starts_with('-')
            && !raw.ends_with('-');
        ok.then(|| Self(raw.to_owned()))
    }

    fn from_env_suffix(suffix: &str) -> Option<Self> {
        let ok = suffix
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if !ok {
            return None;
        }
        Self::parse(&suffix.to_ascii_lowercase().replace('_', "-"))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Slack conversation ID: `C`, `G` or `D` followed by 8-12 of `[A-Z0-9]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChannelId(String);

impl ChannelId {
    pub(crate) fn parse(name: &'static str, raw: &str) -> Result<Self, ConfigError> {
        let mut bytes = raw.bytes();
        let first_ok = matches!(bytes.next(), Some(b'C' | b'G' | b'D'));
        let rest_ok = bytes.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if first_ok && rest_ok && (9..=13).contains(&raw.len()) {
            Ok(Self(raw.to_owned()))
        } else {
            Err(ConfigError::Invalid {
                name,
                reason: "must be a Slack channel ID such as C0123456789",
            })
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Channels(BTreeMap<ChannelName, ChannelId>);

impl Channels {
    pub(super) fn from_env(env: &impl EnvSource) -> Result<Self, ConfigError> {
        let mut map = BTreeMap::new();
        for var in env.names().into_iter().flatten() {
            let Some(suffix) = var.strip_prefix(CHANNEL_PREFIX) else {
                continue;
            };
            let name = ChannelName::from_env_suffix(suffix)
                .ok_or_else(|| ConfigError::BadChannelVariable(var.clone()))?;
            let raw = env
                .get(&var)
                .ok()
                .flatten()
                .ok_or_else(|| ConfigError::BadChannelVariable(var.clone()))?;
            let id = ChannelId::parse("RELAY_CHANNEL_*", &raw)?;
            let _previous = map.insert(name, id);
        }
        if map.is_empty() {
            return Err(ConfigError::Missing("RELAY_CHANNEL_<NAME>"));
        }
        if map.len() > MAX_CHANNELS {
            return Err(ConfigError::Invalid {
                name: "RELAY_CHANNEL_*",
                reason: "more than 64 channels",
            });
        }
        Ok(Self(map))
    }

    pub(crate) fn get(&self, name: &ChannelName) -> Option<&ChannelId> {
        self.0.get(name)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(ChannelName::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(
            ChannelName::from_env_suffix("TEAM_PAYMENTS").unwrap().as_str(),
            "team-payments"
        );
        assert!(ChannelName::from_env_suffix("team").is_none());
        assert!(ChannelName::from_env_suffix("").is_none());
        assert!(ChannelName::from_env_suffix("_X").is_none());
        assert!(ChannelName::parse("ok-1").is_some());
        assert!(ChannelName::parse("../x").is_none());
    }

    #[test]
    fn ids() {
        assert!(ChannelId::parse("t", "C0123456789").is_ok());
        assert!(ChannelId::parse("t", "c0123456789").is_err());
        assert!(ChannelId::parse("t", "C01").is_err());
        assert!(ChannelId::parse("t", "#general").is_err());
    }
}
