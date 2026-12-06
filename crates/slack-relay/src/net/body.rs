use bytes::Bytes;
use http_body_util::{BodyExt, Limited};
use hyper::body::Incoming;

use crate::error::UpstreamError;

/// Reads a response body, failing as soon as it grows past `limit` bytes.
pub(super) async fn collect(body: Incoming, limit: usize) -> Result<Bytes, UpstreamError> {
    Limited::new(body, limit)
        .collect()
        .await
        .map(http_body_util::Collected::to_bytes)
        .map_err(|_| UpstreamError::Unexpected("response_too_large_or_broken"))
}
