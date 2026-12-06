//! Secrets: validated on load, zeroed on drop, never printed.

use std::fmt;

use http::HeaderValue;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecretKind {
    /// Grafana service account token (`glsa_...`).
    GrafanaToken,
    /// Slack bot token (`xoxb-...`).
    SlackBotToken,
    /// Shared HMAC key Grafana signs webhooks with.
    HmacSecret,
}

impl SecretKind {
    pub(super) const fn file_variable(self) -> &'static str {
        match self {
            Self::GrafanaToken => "RELAY_GRAFANA_TOKEN_FILE",
            Self::SlackBotToken => "RELAY_SLACK_BOT_TOKEN_FILE",
            Self::HmacSecret => "RELAY_HMAC_SECRET_FILE",
        }
    }

    fn validate(self, value: &[u8]) -> Result<(), &'static str> {
        match self {
            Self::GrafanaToken => token(
                value,
                b"glsa_",
                20,
                200,
                |b| b.is_ascii_alphanumeric() || b == b'_',
                "must be glsa_ followed by [A-Za-z0-9_]",
            ),
            Self::SlackBotToken => token(
                value,
                b"xoxb-",
                20,
                255,
                |b| b.is_ascii_alphanumeric() || b == b'-',
                "must be xoxb- followed by [A-Za-z0-9-]",
            ),
            Self::HmacSecret => {
                if !(32..=512).contains(&value.len()) {
                    return Err("must be 32-512 bytes");
                }
                if !value.iter().all(u8::is_ascii_graphic) {
                    return Err("must be printable ASCII without spaces");
                }
                Ok(())
            }
        }
    }
}

fn token(
    value: &[u8],
    prefix: &[u8],
    min: usize,
    max: usize,
    allowed: fn(u8) -> bool,
    reason: &'static str,
) -> Result<(), &'static str> {
    if !(min..=max).contains(&value.len()) {
        return Err("has an unexpected length");
    }
    let Some(rest) = value.strip_prefix(prefix) else {
        return Err(reason);
    };
    if rest.is_empty() || !rest.iter().copied().all(allowed) {
        return Err(reason);
    }
    Ok(())
}

/// Removes exactly one trailing line ending, as left by `echo` / `--from-file`.
fn strip_one_newline(mut value: Vec<u8>) -> Vec<u8> {
    if value.last() == Some(&b'\n') {
        let _ = value.pop();
        if value.last() == Some(&b'\r') {
            let _ = value.pop();
        }
    }
    value
}

pub(crate) struct Secret {
    kind: SecretKind,
    value: Zeroizing<Vec<u8>>,
}

impl Secret {
    pub(crate) fn new(kind: SecretKind, raw: Vec<u8>) -> Result<Self, &'static str> {
        let value = Zeroizing::new(strip_one_newline(raw));
        kind.validate(&value)?;
        Ok(Self { kind, value })
    }

    pub(crate) fn expose(&self) -> &[u8] {
        &self.value
    }

    /// `Authorization: Bearer <token>`, marked sensitive so it is never logged by the HTTP stack.
    pub(crate) fn bearer(&self) -> Result<HeaderValue, &'static str> {
        let mut raw = Zeroizing::new(Vec::with_capacity(self.value.len().saturating_add(7)));
        raw.extend_from_slice(b"Bearer ");
        raw.extend_from_slice(&self.value);
        let mut header = HeaderValue::from_bytes(&raw).map_err(|_| "token is not a valid header value")?;
        header.set_sensitive(true);
        Ok(header)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({:?}, [redacted])", self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grafana_token() {
        assert!(Secret::new(SecretKind::GrafanaToken, b"glsa_abcdefghijklmnop_123\n".to_vec()).is_ok());
        assert!(Secret::new(SecretKind::GrafanaToken, b"abcdefghijklmnopqrstuvw".to_vec()).is_err());
        assert!(Secret::new(SecretKind::GrafanaToken, b"glsa_abc def ghij klmnop".to_vec()).is_err());
        assert!(Secret::new(SecretKind::GrafanaToken, b"glsa_abcdefghijklmnop\n\n".to_vec()).is_err());
    }

    #[test]
    fn slack_token() {
        assert!(Secret::new(SecretKind::SlackBotToken, b"xoxb-1234-5678-abcdefgh".to_vec()).is_ok());
        assert!(Secret::new(SecretKind::SlackBotToken, b"xoxp-1234-5678-abcdefgh".to_vec()).is_err());
    }

    #[test]
    fn hmac_secret() {
        assert!(Secret::new(SecretKind::HmacSecret, vec![b'k'; 32]).is_ok());
        assert!(Secret::new(SecretKind::HmacSecret, vec![b'k'; 31]).is_err());
        assert!(
            Secret::new(
                SecretKind::HmacSecret,
                b"has space has space has space has".to_vec()
            )
            .is_err()
        );
    }

    #[test]
    fn debug_is_redacted() {
        let s = Secret::new(SecretKind::SlackBotToken, b"xoxb-1234-5678-abcdefgh".to_vec()).unwrap();
        assert!(!format!("{s:?}").contains("1234"));
        assert!(s.bearer().unwrap().is_sensitive());
    }
}
