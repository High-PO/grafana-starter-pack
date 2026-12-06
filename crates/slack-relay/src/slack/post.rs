//! `chat.postMessage` with a bounded retry for one documented case: a just-uploaded file that
//! Slack has not finished processing (`invalid_blocks` / `invalid_attachments`). Every other
//! error is returned at once.

use std::time::Duration;

use serde_json::Value;

use super::api::{Body, SlackApi};
use super::method::Method;
use crate::error::UpstreamError;

fn retryable(err: &UpstreamError) -> bool {
    matches!(err, UpstreamError::Slack(code) if code == "invalid_blocks" || code == "invalid_attachments")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PostOutcome {
    pub(crate) attempts: u32,
}

pub(crate) async fn post_with_retry(
    api: &SlackApi<'_>,
    message: &Value,
    attempts: u32,
    delay: Duration,
) -> Result<PostOutcome, UpstreamError> {
    let body = serde_json::to_vec(message).map_err(|_| UpstreamError::Unexpected("message_body"))?;
    let mut attempt: u32 = 0;
    loop {
        attempt = attempt
            .checked_add(1)
            .ok_or(UpstreamError::Unexpected("retry_counter"))?;
        match api.call(Method::PostMessage, Body::Json(body.clone())).await {
            Ok(_) => return Ok(PostOutcome { attempts: attempt }),
            Err(err) if retryable(&err) && attempt < attempts => tokio::time::sleep(delay).await,
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_file_processing_errors_retry() {
        assert!(retryable(&UpstreamError::Slack("invalid_blocks".into())));
        assert!(retryable(&UpstreamError::Slack("invalid_attachments".into())));
        assert!(!retryable(&UpstreamError::Slack("not_in_channel".into())));
        assert!(!retryable(&UpstreamError::Timeout("x")));
    }
}
