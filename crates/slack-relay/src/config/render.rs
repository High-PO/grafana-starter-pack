//! How graphs are rendered, and which dashboards may be rendered at all.

use super::EnvSource;
use super::read;
use crate::error::ConfigError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Theme {
    Dark,
    Light,
}

impl Theme {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// Grafana dashboard uid: 1-40 of `[A-Za-z0-9_-]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct DashboardUid(String);

impl DashboardUid {
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        let ok = (1..=40).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        ok.then(|| Self(raw.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RenderSettings {
    pub(crate) timezone: String,
    /// Relative start such as `now-3h`.
    pub(crate) from: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) theme: Theme,
    /// Only panels of these dashboards are rendered.
    pub(crate) dashboards: Vec<DashboardUid>,
}

fn is_timezone(raw: &str) -> bool {
    (1..=64).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-' | b'/'))
}

/// `now-<1-4 digits><m|h|d>`
fn is_relative_from(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix("now-") else {
        return false;
    };
    let Some((digits, unit)) = rest.split_at_checked(rest.len().saturating_sub(1)) else {
        return false;
    };
    (1..=4).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && matches!(unit, "m" | "h" | "d")
}

fn dashboards(raw: &str) -> Option<Vec<DashboardUid>> {
    let list: Option<Vec<_>> = raw.split(',').map(DashboardUid::parse).collect();
    list.filter(|l| (1..=16).contains(&l.len()))
}

fn small(value: u64, name: &'static str) -> Result<u32, ConfigError> {
    u32::try_from(value).map_err(|_| ConfigError::Invalid {
        name,
        reason: "is out of range",
    })
}

impl RenderSettings {
    pub(super) fn from_env(env: &impl EnvSource) -> Result<Self, ConfigError> {
        let timezone = read::optional(env, "RELAY_RENDER_TZ")?.unwrap_or_else(|| "UTC".to_owned());
        if !is_timezone(&timezone) {
            return Err(ConfigError::Invalid {
                name: "RELAY_RENDER_TZ",
                reason: "must be an IANA zone such as UTC or Europe/Berlin",
            });
        }
        let from = read::optional(env, "RELAY_RENDER_FROM")?.unwrap_or_else(|| "now-3h".to_owned());
        if !is_relative_from(&from) {
            return Err(ConfigError::Invalid {
                name: "RELAY_RENDER_FROM",
                reason: "must look like now-3h / now-30m / now-1d",
            });
        }
        let raw_dashboards =
            read::optional(env, "RELAY_RENDER_DASHBOARDS")?.unwrap_or_else(|| "alert-snapshots".to_owned());
        let dashboards = dashboards(&raw_dashboards).ok_or(ConfigError::Invalid {
            name: "RELAY_RENDER_DASHBOARDS",
            reason: "must be 1-16 comma-separated dashboard uids",
        })?;
        Ok(Self {
            timezone,
            from,
            width: small(
                read::bounded(env, "RELAY_RENDER_WIDTH", 1000, 200, 3000)?,
                "RELAY_RENDER_WIDTH",
            )?,
            height: small(
                read::bounded(env, "RELAY_RENDER_HEIGHT", 500, 100, 2000)?,
                "RELAY_RENDER_HEIGHT",
            )?,
            theme: read::choice(env, "RELAY_RENDER_THEME", Theme::Dark, Theme::parse)?,
            dashboards,
        })
    }

    pub(crate) fn allows(&self, uid: &str) -> bool {
        self.dashboards.iter().any(|d| d.as_str() == uid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators() {
        assert!(is_timezone("Europe/Berlin"));
        assert!(!is_timezone("UTC&x=1"));
        assert!(is_relative_from("now-3h"));
        assert!(!is_relative_from("now-3w"));
        assert!(!is_relative_from("now-"));
        assert!(!is_relative_from("now-99999h"));
        assert_eq!(dashboards("a,b").unwrap().len(), 2);
        assert!(dashboards("a,,b").is_none());
        assert!(dashboards("a b").is_none());
    }
}
