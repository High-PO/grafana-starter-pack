use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Request, StatusCode};
use http_body_util::Full;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use super::{body, tls};
use crate::error::{ConfigError, UpstreamError};

/// Which URL schemes a client may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    HttpsOnly,
    HttpOrHttps,
}

/// A response that arrived within the timeout and the size limit.
#[derive(Debug)]
pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Bytes,
}

impl Reply {
    /// The media type of `Content-Type` without parameters, lower-cased.
    pub(crate) fn media_type(&self) -> Option<String> {
        let raw = self.headers.get(http::header::CONTENT_TYPE)?.to_str().ok()?;
        Some(raw.split(';').next()?.trim().to_ascii_lowercase())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Outbound {
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
    timeout: Duration,
}

impl Outbound {
    pub(crate) fn new(scheme: Scheme, timeout: Duration) -> Result<Self, ConfigError> {
        let mut http = HttpConnector::new();
        http.enforce_http(false);
        http.set_connect_timeout(Some(timeout));
        http.set_nodelay(true);
        let builder = HttpsConnectorBuilder::new().with_tls_config(tls::client_config()?);
        let connector = match scheme {
            Scheme::HttpsOnly => builder.https_only(),
            Scheme::HttpOrHttps => builder.https_or_http(),
        }
        .enable_http1()
        .wrap_connector(http);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(4)
            .http1_max_buf_size(64 * 1024)
            .build(connector);
        Ok(Self { client, timeout })
    }

    /// Sends the request and reads at most `limit` bytes of the response. Redirects are not
    /// followed: a 3xx is returned like any other status.
    pub(crate) async fn send(
        &self,
        request: Request<Full<Bytes>>,
        limit: usize,
        what: &'static str,
    ) -> Result<Reply, UpstreamError> {
        let call = async {
            let response = self
                .client
                .request(request)
                .await
                .map_err(|_| UpstreamError::Transport(what))?;
            let (parts, incoming) = response.into_parts();
            let body = body::collect(incoming, limit).await?;
            Ok(Reply {
                status: parts.status,
                headers: parts.headers,
                body,
            })
        };
        tokio::time::timeout(self.timeout, call)
            .await
            .map_err(|_| UpstreamError::Timeout(what))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_clients_build() {
        assert!(Outbound::new(Scheme::HttpsOnly, Duration::from_secs(1)).is_ok());
        assert!(Outbound::new(Scheme::HttpOrHttps, Duration::from_secs(1)).is_ok());
    }
}
