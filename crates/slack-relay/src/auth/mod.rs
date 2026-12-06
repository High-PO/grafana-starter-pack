//! Webhook authentication. Grafana signs every webhook with HMAC-SHA256 over
//! `"<unix timestamp>:<body>"` and sends the timestamp and the hex signature in two headers.
//! A request is accepted only if both headers are well-formed, the timestamp is within the
//! allowed skew, the signature matches (constant-time), and the signature was not seen before.
//! The body is authenticated before it is parsed.

mod hex;
mod replay;
mod signature;
mod timestamp;

pub(crate) use replay::ReplayGuard;

use std::time::Duration;

use http::HeaderMap;

use crate::config::Secret;
use crate::error::RequestError;

pub(crate) const SIGNATURE_HEADER: &str = "x-grafana-alerting-signature";
pub(crate) const TIMESTAMP_HEADER: &str = "x-grafana-alerting-timestamp";

/// Exactly one header value, visible ASCII.
fn single_header<'a>(headers: &'a HeaderMap, name: &str) -> Result<&'a str, RequestError> {
    let mut values = headers.get_all(name).iter();
    let first = values
        .next()
        .ok_or(RequestError::Unauthorized("signature_header_missing"))?;
    if values.next().is_some() {
        return Err(RequestError::Unauthorized("signature_header_repeated"));
    }
    first
        .to_str()
        .map_err(|_| RequestError::Unauthorized("signature_header_not_ascii"))
}

#[derive(Debug)]
pub(crate) struct Verifier<'a> {
    pub(crate) secret: &'a Secret,
    pub(crate) max_skew: Duration,
    pub(crate) replay: &'a ReplayGuard,
}

impl Verifier<'_> {
    pub(crate) fn verify(&self, headers: &HeaderMap, body: &[u8], now: u64) -> Result<(), RequestError> {
        let ts_raw = single_header(headers, TIMESTAMP_HEADER)?;
        let sig_raw = single_header(headers, SIGNATURE_HEADER)?;
        let ts = timestamp::parse(ts_raw).ok_or(RequestError::Unauthorized("timestamp_malformed"))?;
        if !timestamp::within(ts, now, self.max_skew) {
            return Err(RequestError::Unauthorized("timestamp_out_of_window"));
        }
        let sig = hex::decode_32(sig_raw).ok_or(RequestError::Unauthorized("signature_malformed"))?;
        if !signature::valid(self.secret.expose(), ts_raw, body, &sig) {
            return Err(RequestError::Unauthorized("signature_mismatch"));
        }
        self.replay.check_and_record(sig, ts, now, self.max_skew)
    }
}

#[cfg(test)]
pub(crate) fn sign_for_test(secret: &[u8], ts: u64, body: &[u8]) -> String {
    signature::sign_hex(secret, &ts.to_string(), body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SecretKind;

    const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

    fn headers(ts: &str, sig: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        let _ = h.insert(TIMESTAMP_HEADER, ts.parse().unwrap());
        let _ = h.insert(SIGNATURE_HEADER, sig.parse().unwrap());
        h
    }

    fn verify(h: &HeaderMap, body: &[u8], now: u64, guard: &ReplayGuard) -> Result<(), RequestError> {
        let secret = Secret::new(SecretKind::HmacSecret, KEY.to_vec()).unwrap();
        Verifier {
            secret: &secret,
            max_skew: Duration::from_secs(300),
            replay: guard,
        }
        .verify(h, body, now)
    }

    #[test]
    fn accepts_valid_once() {
        let guard = ReplayGuard::new(16);
        let sig = sign_for_test(KEY, 1000, b"{}");
        let h = headers("1000", &sig);
        assert!(verify(&h, b"{}", 1100, &guard).is_ok());
        assert_eq!(
            verify(&h, b"{}", 1100, &guard),
            Err(RequestError::Unauthorized("replayed"))
        );
    }

    #[test]
    fn rejects_tampering() {
        let guard = ReplayGuard::new(16);
        let sig = sign_for_test(KEY, 1000, b"{}");
        assert!(verify(&headers("1000", &sig), b"{ }", 1000, &guard).is_err());
        assert!(verify(&headers("1001", &sig), b"{}", 1000, &guard).is_err());
        assert!(verify(&headers("1000", &sig), b"{}", 1400, &guard).is_err());
        assert!(verify(&headers("1000", &sig.to_uppercase()), b"{}", 1000, &guard).is_err());
        assert!(verify(&headers("+1000", &sig), b"{}", 1000, &guard).is_err());
        assert!(verify(&HeaderMap::new(), b"{}", 1000, &guard).is_err());
    }
}
