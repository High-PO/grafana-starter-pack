//! Grafana's version for the message footer, asked once (`/api/health`) and cached on success.

use bytes::Bytes;
use http::{Method, Request, StatusCode};
use http_body_util::Full;
use serde::Deserialize;
use tokio::sync::OnceCell;

use crate::config::GrafanaUrl;
use crate::net::Outbound;

#[derive(Deserialize)]
struct Health {
    version: String,
}

fn valid_version(v: &str) -> bool {
    (1..=32).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
}

#[derive(Debug, Default)]
pub(crate) struct VersionCache {
    cell: OnceCell<String>,
}

impl VersionCache {
    async fn fetch(client: &Outbound, base: &GrafanaUrl) -> Option<String> {
        let url = base.join(&["api", "health"]).ok()?;
        let request = Request::builder()
            .method(Method::GET)
            .uri(url.as_str())
            .body(Full::new(Bytes::new()))
            .ok()?;
        let reply = client.send(request, 64 * 1024, "grafana_health").await.ok()?;
        if reply.status != StatusCode::OK {
            return None;
        }
        let health: Health = serde_json::from_slice(&reply.body).ok()?;
        valid_version(&health.version).then_some(health.version)
    }

    /// The cached version, fetching it if needed. `None` if Grafana did not answer properly.
    pub(crate) async fn get(&self, client: &Outbound, base: &GrafanaUrl) -> Option<String> {
        if let Some(v) = self.cell.get() {
            return Some(v.clone());
        }
        let version = Self::fetch(client, base).await?;
        Some(self.cell.get_or_init(|| async { version }).await.clone())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_shape() {
        assert!(super::valid_version("13.3.2"));
        assert!(super::valid_version("12.0.1+security-01"));
        assert!(!super::valid_version("<b>"));
        assert!(!super::valid_version(""));
    }
}
