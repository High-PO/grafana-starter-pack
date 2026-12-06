//! `GET <grafana>/render/d-solo/<uid>/_?orgId=1&panelId=..` → validated PNG bytes.

use bytes::Bytes;
use http::{Method, Request, StatusCode, header};
use http_body_util::Full;

use super::png;
use crate::config::{GrafanaUrl, RenderSettings, Secret};
use crate::error::UpstreamError;
use crate::net::Outbound;
use crate::panel::PanelRef;

fn render_url(
    base: &GrafanaUrl,
    panel: &PanelRef,
    settings: &RenderSettings,
) -> Result<url::Url, UpstreamError> {
    let mut url = base
        .join(&["render", "d-solo", panel.dashboard_uid.as_str(), "_"])
        .map_err(|_| UpstreamError::Unexpected("render_url"))?;
    let _ = url
        .query_pairs_mut()
        .append_pair("orgId", "1")
        .append_pair("panelId", &panel.panel_id.to_string())
        .append_pair("width", &settings.width.to_string())
        .append_pair("height", &settings.height.to_string())
        .append_pair("from", &settings.from)
        .append_pair("to", "now")
        .append_pair("tz", &settings.timezone)
        .append_pair("theme", settings.theme.as_str());
    Ok(url)
}

pub(crate) struct RenderCall<'a> {
    pub(crate) client: &'a Outbound,
    pub(crate) base: &'a GrafanaUrl,
    pub(crate) token: &'a Secret,
    pub(crate) settings: &'a RenderSettings,
    pub(crate) max_bytes: usize,
}

impl std::fmt::Debug for RenderCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RenderCall")
    }
}

/// Largest PNG edge accepted from the renderer (guards against decompression bombs downstream).
const MAX_EDGE: u32 = 8192;

/// The renderer may enlarge a request (image renderer v5 never renders below 1000x500) but never
/// shrinks it, so a valid answer is at least the requested size and at most `MAX_EDGE` per side.
fn size_ok(actual: (u32, u32), requested: (u32, u32)) -> bool {
    let (w, h) = actual;
    (requested.0..=MAX_EDGE).contains(&w) && (requested.1..=MAX_EDGE).contains(&h)
}

/// Renders one panel. The answer must be `200 image/png` with a PNG whose size passes [`size_ok`].
pub(crate) async fn render(call: &RenderCall<'_>, panel: &PanelRef) -> Result<Bytes, UpstreamError> {
    let url = render_url(call.base, panel, call.settings)?;
    let auth = call
        .token
        .bearer()
        .map_err(|_| UpstreamError::Unexpected("grafana_token_header"))?;
    let request = Request::builder()
        .method(Method::GET)
        .uri(url.as_str())
        .header(header::AUTHORIZATION, auth)
        .header(header::ACCEPT, "image/png")
        .body(Full::new(Bytes::new()))
        .map_err(|_| UpstreamError::Unexpected("render_request"))?;
    let reply = call
        .client
        .send(request, call.max_bytes, "grafana_render")
        .await?;
    if reply.status != StatusCode::OK {
        return Err(UpstreamError::Unexpected("grafana_render_status"));
    }
    if reply.media_type().as_deref() != Some("image/png") {
        return Err(UpstreamError::Unexpected("grafana_render_content_type"));
    }
    let requested = (call.settings.width, call.settings.height);
    if !png::dimensions(&reply.body).is_some_and(|actual| size_ok(actual, requested)) {
        return Err(UpstreamError::Unexpected("grafana_render_not_expected_png"));
    }
    Ok(reply.body)
}

#[cfg(test)]
pub(crate) use png::fake as fake_png;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::testing;

    #[test]
    fn size_rules() {
        assert!(size_ok((1000, 500), (1000, 500)));
        assert!(size_ok((1000, 500), (800, 400)));
        assert!(!size_ok((999, 500), (1000, 500)));
        assert!(!size_ok((1000, 8193), (1000, 500)));
        assert!(!size_ok((0, 0), (200, 100)));
    }

    #[test]
    fn url_is_escaped_and_complete() {
        let cfg = testing::config();
        let panel = crate::panel::parse_panel_url("https://x/d/alert-snapshots?viewPanel=7").unwrap();
        let url = render_url(&cfg.grafana_url, &panel, &cfg.render).unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:1/render/d-solo/alert-snapshots/_?orgId=1&panelId=7&width=1000&height=500&from=now-3h&to=now&tz=UTC&theme=dark"
        );
    }
}
