//! Header and body checks before anything is read into memory beyond the limit.

use bytes::Bytes;
use http::{HeaderMap, header};
use http_body_util::{BodyExt, Limited};
use hyper::body::Incoming;

use crate::error::RequestError;

/// `application/json`, optionally with `charset=utf-8`; nothing else.
fn content_type_ok(headers: &HeaderMap) -> bool {
    let mut values = headers.get_all(header::CONTENT_TYPE).iter();
    let (Some(value), None) = (values.next(), values.next()) else {
        return false;
    };
    let Ok(raw) = value.to_str() else { return false };
    let lower = raw.to_ascii_lowercase();
    let mut parts = lower.split(';').map(str::trim);
    let media_ok = parts.next() == Some("application/json");
    let params: Vec<&str> = parts.collect();
    media_ok && (params.is_empty() || params == ["charset=utf-8"])
}

/// Content-Length is required (no chunked bodies) and must fit the limit.
fn declared_length(headers: &HeaderMap, max: usize) -> Result<usize, RequestError> {
    if headers.contains_key(header::TRANSFER_ENCODING) {
        return Err(RequestError::BadRequest("transfer_encoding_not_allowed"));
    }
    let mut values = headers.get_all(header::CONTENT_LENGTH).iter();
    let (Some(value), None) = (values.next(), values.next()) else {
        return Err(RequestError::BadRequest("content_length_required"));
    };
    let raw = value
        .to_str()
        .map_err(|_| RequestError::BadRequest("content_length_invalid"))?;
    if raw.is_empty() || raw.len() > 10 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(RequestError::BadRequest("content_length_invalid"));
    }
    let length: usize = raw
        .parse()
        .map_err(|_| RequestError::BadRequest("content_length_invalid"))?;
    if length == 0 {
        return Err(RequestError::BadRequest("empty_body"));
    }
    if length > max {
        return Err(RequestError::PayloadTooLarge);
    }
    Ok(length)
}

pub(super) fn check_headers(headers: &HeaderMap, max: usize) -> Result<usize, RequestError> {
    if !content_type_ok(headers) {
        return Err(RequestError::UnsupportedMediaType);
    }
    declared_length(headers, max)
}

pub(super) async fn read_body(body: Incoming, declared: usize, max: usize) -> Result<Bytes, RequestError> {
    let bytes = Limited::new(body, max)
        .collect()
        .await
        .map_err(|_| RequestError::PayloadTooLarge)?
        .to_bytes();
    if bytes.len() == declared {
        Ok(bytes)
    } else {
        Err(RequestError::BadRequest("body_length_mismatch"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            let _ = m.append(*k, v.parse().unwrap());
        }
        m
    }

    #[test]
    fn headers() {
        assert_eq!(
            check_headers(
                &h(&[("content-type", "application/json"), ("content-length", "10")]),
                100
            ),
            Ok(10)
        );
        assert!(
            check_headers(
                &h(&[
                    ("content-type", "application/json; charset=UTF-8"),
                    ("content-length", "1")
                ]),
                100
            )
            .is_ok()
        );
        for bad in [
            h(&[("content-type", "text/plain"), ("content-length", "10")]),
            h(&[
                ("content-type", "application/json; boundary=x"),
                ("content-length", "10"),
            ]),
            h(&[("content-type", "application/json")]),
            h(&[("content-type", "application/json"), ("content-length", "+10")]),
            h(&[("content-type", "application/json"), ("content-length", "0")]),
            h(&[("content-type", "application/json"), ("content-length", "101")]),
            h(&[
                ("content-type", "application/json"),
                ("content-length", "1"),
                ("content-length", "1"),
            ]),
            h(&[
                ("content-type", "application/json"),
                ("content-length", "1"),
                ("transfer-encoding", "chunked"),
            ]),
        ] {
            assert!(check_headers(&bad, 100).is_err(), "{bad:?}");
        }
    }
}
