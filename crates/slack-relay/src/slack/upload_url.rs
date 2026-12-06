//! The upload URL comes from Slack's answer. It is used only if it points at Slack's file host,
//! so a tampered or unexpected answer cannot make the relay send data elsewhere.

use url::Url;

use crate::config::Endpoints;

pub(super) fn validate(raw: &str, endpoints: &Endpoints) -> Option<Url> {
    if raw.len() > 2048 {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let scheme_ok = url.scheme() == "https" || (!endpoints.upload_requires_https && url.scheme() == "http");
    let host_ok = url.host_str() == Some(endpoints.upload_host.as_str());
    let port_ok = !endpoints.upload_requires_https || url.port().is_none();
    let clean = url.username().is_empty() && url.password().is_none() && url.fragment().is_none();
    (scheme_ok && host_ok && port_ok && clean).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_slack_files_host() {
        let e = Endpoints::production().unwrap();
        assert!(validate("https://files.slack.com/upload/v1/abc", &e).is_some());
        for bad in [
            "http://files.slack.com/upload/v1/abc",
            "https://files.slack.com.evil.example/upload",
            "https://evil.example/upload",
            "https://user@files.slack.com/upload",
            "https://files.slack.com:8443/upload",
            "https://169.254.169.254/latest",
            "not a url",
        ] {
            assert!(validate(bad, &e).is_none(), "{bad}");
        }
    }
}
