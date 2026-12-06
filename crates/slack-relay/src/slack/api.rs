//! One Slack API call: fixed method, bounded response, `ok: true` required.

use bytes::Bytes;
use http::{Method as HttpMethod, Request, StatusCode, header};
use http_body_util::Full;
use serde::Deserialize;

use super::error_code;
use super::method::Method;
use crate::config::{Endpoints, Secret};
use crate::error::UpstreamError;
use crate::net::{Outbound, Reply};

const MAX_RESPONSE_BYTES: usize = 1 << 20;

#[derive(Deserialize)]
struct Envelope {
    ok: bool,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Debug)]
pub(super) enum Body {
    Form(String),
    Json(Vec<u8>),
}

impl Body {
    const fn content_type(&self) -> &'static str {
        match self {
            Self::Form(_) => "application/x-www-form-urlencoded",
            Self::Json(_) => "application/json; charset=utf-8",
        }
    }

    fn into_bytes(self) -> Bytes {
        match self {
            Self::Form(s) => Bytes::from(s),
            Self::Json(v) => Bytes::from(v),
        }
    }
}

pub(crate) struct SlackApi<'a> {
    pub(crate) client: &'a Outbound,
    pub(crate) endpoints: &'a Endpoints,
    pub(crate) token: &'a Secret,
}

impl std::fmt::Debug for SlackApi<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SlackApi")
    }
}

impl SlackApi<'_> {
    pub(super) async fn call(&self, method: Method, body: Body) -> Result<Reply, UpstreamError> {
        let url = self
            .endpoints
            .slack_api
            .join(method.name())
            .map_err(|_| UpstreamError::Unexpected("slack_url"))?;
        let auth = self
            .token
            .bearer()
            .map_err(|_| UpstreamError::Unexpected("slack_token_header"))?;
        let request = Request::builder()
            .method(HttpMethod::POST)
            .uri(url.as_str())
            .header(header::AUTHORIZATION, auth)
            .header(header::CONTENT_TYPE, body.content_type())
            .body(Full::new(body.into_bytes()))
            .map_err(|_| UpstreamError::Unexpected("slack_request"))?;
        let reply = self
            .client
            .send(request, MAX_RESPONSE_BYTES, method.name())
            .await?;
        if reply.status != StatusCode::OK {
            return Err(UpstreamError::Unexpected("slack_status"));
        }
        if reply.media_type().as_deref() != Some("application/json") {
            return Err(UpstreamError::Unexpected("slack_content_type"));
        }
        let envelope: Envelope = serde_json::from_slice(&reply.body)
            .map_err(|_| UpstreamError::Unexpected("slack_response_not_json"))?;
        if !envelope.ok {
            return Err(UpstreamError::Slack(error_code::sanitize(
                envelope.error.as_deref(),
            )));
        }
        Ok(reply)
    }
}
