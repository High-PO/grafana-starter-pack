use std::sync::Arc;

use bytes::Bytes;
use http::{Method, Request, StatusCode};
use http_body_util::Full;
use serde_json::Value;

use super::fake::{self, Fake, Seen};
use crate::app::App;
use crate::auth::{SIGNATURE_HEADER, TIMESTAMP_HEADER, sign_for_test};
use crate::clock::Clock;
use crate::config::testing;
use crate::grafana::render::fake_png;
use crate::net::{Outbound, Scheme};
use crate::server;

const NOW: u64 = 1_800_000_000;

#[derive(Debug)]
struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> u64 {
        NOW
    }
}

struct Env {
    grafana: Fake,
    slack: Fake,
    relay: String,
    client: Outbound,
}

fn json(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}

async fn grafana(png: Vec<u8>) -> Fake {
    fake::start(Arc::new(move |s: &Seen, _| {
        if s.path == "/api/health" {
            return (
                StatusCode::OK,
                "application/json",
                br#"{"version":"13.3.2"}"#.to_vec(),
            );
        }
        if s.headers.get("authorization").and_then(|v| v.to_str().ok())
            != Some("Bearer glsa_testtoken0123456789")
        {
            return (StatusCode::UNAUTHORIZED, "text/plain", Vec::new());
        }
        (StatusCode::OK, "image/png", png.clone())
    }))
    .await
}

/// Slack fake. The first `chat.postMessage` fails with `invalid_blocks` when `flaky`.
async fn slack(upload_url: Arc<std::sync::OnceLock<String>>, flaky: bool) -> Fake {
    fake::start(Arc::new(move |s: &Seen, n| match s.path.as_str() {
        "/api/files.getUploadURLExternal" => {
            let url = upload_url.get().cloned().unwrap_or_default();
            (
                StatusCode::OK,
                "application/json",
                json(&serde_json::json!({"ok": true, "upload_url": url, "file_id": "F0TESTFILE1"})),
            )
        }
        "/upload" => (StatusCode::OK, "text/plain", b"OK".to_vec()),
        "/api/chat.postMessage" if flaky && n == 1 => (
            StatusCode::OK,
            "application/json",
            br#"{"ok":false,"error":"invalid_blocks"}"#.to_vec(),
        ),
        "/api/files.completeUploadExternal" | "/api/chat.postMessage" => {
            (StatusCode::OK, "application/json", br#"{"ok":true}"#.to_vec())
        }
        _ => (StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    }))
    .await
}

async fn setup(png: Vec<u8>, flaky: bool, upload_override: Option<&str>) -> Env {
    let grafana = grafana(png).await;
    let upload_url = Arc::new(std::sync::OnceLock::new());
    let slack = slack(Arc::clone(&upload_url), flaky).await;
    let _ = upload_url.set(upload_override.map_or_else(|| format!("{}/upload", slack.url()), str::to_owned));
    let cfg = testing::with_fakes(testing::config(), &grafana.url(), &slack.url(), "127.0.0.1");
    let app = Arc::new(App::with_clock(cfg, Arc::new(Fixed)).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay = format!("http://{}", listener.local_addr().unwrap());
    drop(tokio::spawn(server::serve(app, listener, std::future::pending())));
    let client = Outbound::new(Scheme::HttpOrHttps, std::time::Duration::from_secs(10)).unwrap();
    Env {
        grafana,
        slack,
        relay,
        client,
    }
}

fn payload(status: &str, panel: bool) -> Vec<u8> {
    let panel_url = if panel {
        "https://g.example/d/alert-snapshots?orgId=1&viewPanel=7"
    } else {
        ""
    };
    json(&serde_json::json!({
        "receiver": "slack-default", "status": status, "orgId": 1, "groupKey": "k", "truncatedAlerts": 0,
        "title": "🔴 Firing 2 · NodeMemoryHigh", "state": "alerting", "version": "1", "externalURL": "https://g.example/",
        "message": "• *[warning]* n1 memory is 96% used <!channel>",
        "groupLabels": {}, "commonLabels": {}, "commonAnnotations": {},
        "alerts": [
            {"status": status, "labels": {}, "annotations": {}, "generatorURL": "https://g.example/alerting/grafana/x/view",
             "panelURL": panel_url, "fingerprint": "f", "values": {"A": 0.96}},
            {"status": status, "labels": {}, "annotations": {}, "panelURL": panel_url}
        ]
    }))
}

async fn post(env: &Env, path: &str, body: Vec<u8>, ts: u64, sign_with: &[u8]) -> StatusCode {
    let sig = sign_for_test(sign_with, ts, &body);
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("{}{path}", env.relay))
        .header("content-type", "application/json")
        .header("content-length", body.len())
        .header(TIMESTAMP_HEADER, ts.to_string())
        .header(SIGNATURE_HEADER, sig)
        .body(Full::new(Bytes::from(body)))
        .unwrap();
    env.client.send(request, 4096, "test").await.unwrap().status
}

fn sent_message(env: &Env) -> Value {
    let posts = env.slack.calls("/api/chat.postMessage");
    serde_json::from_slice(&posts.last().unwrap().body).unwrap()
}

#[tokio::test]
async fn firing_alert_with_graph_in_one_message() {
    let env = setup(fake_png(1000, 500), true, None).await;
    let status = post(
        &env,
        "/send/default",
        payload("firing", true),
        NOW,
        testing::HMAC.as_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let renders: Vec<_> = env.grafana.calls("/render/d-solo/alert-snapshots/_");
    assert_eq!(renders.len(), 1, "two alerts on one panel render once");
    assert!(renders[0].query.contains("panelId=7&width=1000&height=500"));

    let complete = env.slack.calls("/api/files.completeUploadExternal");
    let body: Value = serde_json::from_slice(&complete[0].body).unwrap();
    assert_eq!(body["channel_id"], "C0000000IMG");
    assert!(
        env.slack.calls("/upload")[0]
            .headers
            .get("authorization")
            .is_none(),
        "no token to the upload host"
    );

    assert_eq!(
        env.slack.calls("/api/chat.postMessage").len(),
        2,
        "retried after invalid_blocks"
    );
    let msg = sent_message(&env);
    assert_eq!(msg["channel"], "C0000000001");
    let att = &msg["attachments"][0];
    assert_eq!(att["color"], "#D63232");
    let blocks = att["blocks"].as_array().unwrap();
    assert_eq!(
        blocks[0]["text"]["text"],
        "*<https://g.example/alerting/grafana/x/view|🔴 Firing 2 · NodeMemoryHigh>*"
    );
    assert!(
        blocks[1]["text"]["text"]
            .as_str()
            .unwrap()
            .ends_with("&lt;!channel&gt;"),
        "mentions are escaped"
    );
    assert_eq!(blocks[2]["slack_file"]["id"], "F0TESTFILE1");
    assert!(
        blocks[3]["elements"][1]["text"]
            .as_str()
            .unwrap()
            .starts_with("Grafana v13.3.2 | ")
    );
}

#[tokio::test]
async fn resolved_without_panel_sends_text_only() {
    let env = setup(fake_png(1000, 500), false, None).await;
    assert_eq!(
        post(
            &env,
            "/send/default",
            payload("resolved", false),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert!(env.grafana.calls("/render/d-solo/alert-snapshots/_").is_empty());
    assert_eq!(sent_message(&env)["attachments"][0]["color"], "#36a64f");
}

#[tokio::test]
async fn unsigned_tampered_stale_and_replayed_requests_are_rejected() {
    let env = setup(fake_png(1000, 500), false, None).await;
    let body = payload("firing", false);
    assert_eq!(
        post(
            &env,
            "/send/default",
            body.clone(),
            NOW,
            b"wrong-secret-wrong-secret-wrong-secret"
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        post(
            &env,
            "/send/default",
            body.clone(),
            NOW - 301,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        post(&env, "/send/default", body.clone(), NOW, testing::HMAC.as_bytes()).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(&env, "/send/default", body, NOW, testing::HMAC.as_bytes()).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        env.slack.calls("/api/chat.postMessage").len(),
        1,
        "only the valid request reached Slack"
    );
}

#[tokio::test]
async fn unknown_channel_after_authentication() {
    let env = setup(fake_png(1000, 500), false, None).await;
    assert_eq!(
        post(
            &env,
            "/send/oncall",
            payload("firing", false),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert!(env.slack.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn wrong_png_size_skips_the_graph() {
    let env = setup(fake_png(10, 10), false, None).await;
    assert_eq!(
        post(
            &env,
            "/send/default",
            payload("firing", true),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert!(env.slack.calls("/upload").is_empty());
    assert_eq!(
        sent_message(&env)["attachments"][0]["blocks"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[tokio::test]
async fn renderer_minimum_size_is_accepted() {
    // Grafana image renderer v5 scales requests below 1000x500 up; a larger PNG is fine.
    let env = setup(fake_png(1500, 700), false, None).await;
    assert_eq!(
        post(
            &env,
            "/send/default",
            payload("firing", true),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(env.slack.calls("/upload").len(), 1);
}

#[tokio::test]
async fn absurd_png_size_skips_the_graph() {
    let env = setup(fake_png(100_000, 100_000), false, None).await;
    assert_eq!(
        post(
            &env,
            "/send/default",
            payload("firing", true),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert!(env.slack.calls("/upload").is_empty());
}

#[tokio::test]
async fn foreign_upload_url_is_never_contacted() {
    let env = setup(fake_png(1000, 500), false, Some("http://169.254.169.254/upload")).await;
    assert_eq!(
        post(
            &env,
            "/send/default",
            payload("firing", true),
            NOW,
            testing::HMAC.as_bytes()
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert!(env.slack.calls("/upload").is_empty());
    assert!(env.slack.calls("/api/files.completeUploadExternal").is_empty());
}

#[tokio::test]
async fn health_and_strict_routing() {
    let env = setup(fake_png(1000, 500), false, None).await;
    let get = |path: &str| {
        Request::builder()
            .method(Method::GET)
            .uri(format!("{}{path}", env.relay))
            .body(Full::new(Bytes::new()))
            .unwrap()
    };
    assert_eq!(
        env.client.send(get("/healthz"), 64, "t").await.unwrap().status,
        StatusCode::OK
    );
    assert_eq!(
        env.client
            .send(get("/send/default"), 64, "t")
            .await
            .unwrap()
            .status,
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        env.client.send(get("/metrics"), 64, "t").await.unwrap().status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        env.client
            .send(get("/healthz?x=1"), 64, "t")
            .await
            .unwrap()
            .status,
        StatusCode::BAD_REQUEST
    );
}
