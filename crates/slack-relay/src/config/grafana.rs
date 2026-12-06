//! The in-cluster Grafana base URL.

use url::Url;

use crate::error::ConfigError;

const NAME: &str = "RELAY_GRAFANA_URL";

/// `http(s)://host[:port][/sub/path]` without credentials, query or fragment.
#[derive(Debug, Clone)]
pub(crate) struct GrafanaUrl(Url);

impl GrafanaUrl {
    pub(crate) fn parse(raw: &str) -> Result<Self, ConfigError> {
        let invalid = |reason| ConfigError::Invalid { name: NAME, reason };
        let mut url = Url::parse(raw).map_err(|_| invalid("must be an absolute URL"))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(invalid("scheme must be http or https"));
        }
        if url.host_str().is_none_or(str::is_empty) {
            return Err(invalid("must have a host"));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(invalid("must not contain credentials"));
        }
        if url.query().is_some() || url.fragment().is_some() {
            return Err(invalid("must not contain a query or fragment"));
        }
        let trimmed = url.path().trim_end_matches('/').to_owned();
        url.set_path(&trimmed);
        Ok(Self(url))
    }

    /// A URL below the base: `segments` are appended as escaped path segments.
    pub(crate) fn join(&self, segments: &[&str]) -> Result<Url, ConfigError> {
        let mut url = self.0.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|()| ConfigError::Internal("grafana url base"))?;
            let _ = path.pop_if_empty();
            let _ = path.extend(segments);
        }
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts() {
        let u = GrafanaUrl::parse("http://grafana.monitoring/").unwrap();
        assert_eq!(
            u.join(&["api", "health"]).unwrap().as_str(),
            "http://grafana.monitoring/api/health"
        );
        let sub = GrafanaUrl::parse("https://g.example/grafana").unwrap();
        assert_eq!(
            sub.join(&["render", "d-solo", "x/../y"]).unwrap().as_str(),
            "https://g.example/grafana/render/d-solo/x%2F..%2Fy"
        );
    }

    #[test]
    fn rejects() {
        for bad in [
            "grafana",
            "ftp://g",
            "http://u:p@g",
            "http://g/?a=1",
            "http://g/#f",
            "http://",
        ] {
            assert!(GrafanaUrl::parse(bad).is_err(), "{bad}");
        }
    }
}
