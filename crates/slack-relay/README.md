# slack-relay

Receives HMAC-signed Grafana alert webhooks and posts each one to Slack as a single Grafana-style
message with the rendered panel graph inside it. HTTP/1.1 only, rustls with post-quantum key
exchange, no `unsafe`, no panicking code paths, strict `RELAY_*` configuration.

```bash
cargo test -p slack-relay
docker build -f crates/slack-relay/Dockerfile -t slack-relay:dev .    # from the repository root
```

See [docs/slack-relay.md](../../docs/slack-relay.md) and [docs/security.md](../../docs/security.md).
