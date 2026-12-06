//! A valid configuration for tests, built through the real loader.

use super::source::MapEnv;

use super::{Config, Endpoints};

pub(crate) const HMAC: &str = "test-hmac-secret-0123456789abcdef-0123";

pub(crate) fn env() -> MapEnv {
    let mut env = MapEnv::default();
    for (k, v) in [
        ("RELAY_GRAFANA_URL", "http://127.0.0.1:1"),
        ("RELAY_GRAFANA_TOKEN", "glsa_testtoken0123456789"),
        ("RELAY_SLACK_BOT_TOKEN", "xoxb-test-0123456789-abc"),
        ("RELAY_HMAC_SECRET", HMAC),
        ("RELAY_CHANNEL_DEFAULT", "C0000000001"),
        ("RELAY_IMAGE_CHANNEL", "C0000000IMG"),
        ("RELAY_POST_RETRY_DELAY_MS", "100"),
    ] {
        let _ = env.vars.insert(k.to_owned(), v.to_owned());
    }
    env
}

pub(crate) fn config() -> Config {
    Config::load(&env()).unwrap()
}

/// Points Slack and Grafana at local fake servers.
pub(crate) fn with_fakes(mut cfg: Config, grafana: &str, slack: &str, upload_host: &str) -> Config {
    cfg.grafana_url = super::GrafanaUrl::parse(grafana).unwrap();
    cfg.endpoints = Endpoints {
        slack_api: url::Url::parse(&format!("{slack}/api/")).unwrap(),
        upload_host: upload_host.to_owned(),
        upload_requires_https: false,
    };
    cfg
}

#[test]
fn loads_valid_config() {
    let cfg = config();
    assert_eq!(cfg.channels.names().collect::<Vec<_>>(), ["default"]);
    assert_eq!(cfg.limits.max_images, 4);
}

#[test]
fn rejects_unknown_relay_variable() {
    let mut env = env();
    let _ = env.vars.insert("RELAY_RENDER_WIDHT".to_owned(), "1".to_owned());
    assert!(Config::load(&env).is_err());
}

#[test]
fn rejects_both_inline_and_file_secret() {
    let mut env = env();
    let _ = env
        .vars
        .insert("RELAY_HMAC_SECRET_FILE".to_owned(), "/x".to_owned());
    assert!(Config::load(&env).is_err());
}

#[test]
fn reads_secret_from_file() {
    let mut env = env();
    let _ = env.vars.remove("RELAY_HMAC_SECRET");
    let _ = env
        .vars
        .insert("RELAY_HMAC_SECRET_FILE".to_owned(), "/s".to_owned());
    let _ = env
        .files
        .insert("/s".to_owned(), format!("{HMAC}\n").into_bytes());
    assert!(Config::load(&env).is_ok());
}

#[test]
fn rejects_out_of_range_and_garbage() {
    for (k, v) in [
        ("RELAY_MAX_IMAGES", "11"),
        ("RELAY_MAX_IMAGES", "-1"),
        ("RELAY_MAX_IMAGES", " 4"),
        ("RELAY_RENDER_THEME", "blue"),
        ("RELAY_UNKNOWN_FIELDS", "maybe"),
        ("RELAY_CHANNEL_lower", "C0000000001"),
        ("RELAY_CHANNEL_OPS", "#ops"),
        ("RELAY_LISTEN_ADDR", "8080"),
        ("RELAY_IMAGE_CHANNEL", ""),
    ] {
        let mut env = env();
        let _ = env.vars.insert(k.to_owned(), v.to_owned());
        assert!(Config::load(&env).is_err(), "{k}={v}");
    }
}
