# Slack relay: text and graph in one message

Grafana's Slack integration, with a bot token, posts the alert text as the message and the graph as
a **thread reply** with a `Firing: <name>, Labels: ...` comment. That behaviour is hard-coded in
the Slack notifier. The relay (Rust, `crates/slack-relay`) replaces it:

```
Grafana ─signed webhook─▶ slack-relay ─/render/d-solo─▶ Grafana + image renderer
                              │
                              ├─ files.getUploadURLExternal → upload → completeUploadExternal(image channel)
                              └─ chat.postMessage: colored box [title link · text · graph · "Grafana vX | time"]
```

1. Grafana signs the webhook (HMAC-SHA256 over `"<timestamp>:<body>"`). The relay verifies the
   signature in constant time, checks the timestamp window and rejects replays, **before** it parses
   the body.
2. The payload is checked against the exact field list Grafana sends and validated (status values,
   alert count, lengths, URLs). Anything unexpected is an error.
3. The panel behind each alert's `panelURL` (from the rule's `__dashboardUid__` / `__panelId__`
   annotations) is rendered with a Viewer service account token, at most once per panel and
   `RELAY_MAX_IMAGES` per message. Only dashboards in `RELAY_RENDER_DASHBOARDS` are rendered, and
   the answer must be a PNG at least the requested size and at most 8192×8192.
4. The PNG is uploaded to Slack and shared to the **image channel**; the alert is posted as one
   top-level message whose colored box contains the graph.
5. If a graph cannot be rendered or uploaded, the alert goes out without it (`RELAY_ON_RENDER_FAILURE`).
   If Slack rejects the message with graphs, it is resent as text (`RELAY_ON_IMAGE_POST_FAILURE`).
   If Slack rejects it anyway, the relay answers 502 and Grafana retries.

Images only live in memory. Nothing is written to disk. See [security.md](security.md) for the
complete list of checks.

## Why an image channel

A file uploaded by a bot is only visible to people when it is shared to a channel. Unshared files
render as broken images, and a file attached to the alert message itself is drawn above the
colored box instead of inside it. Sharing to a separate channel and referencing the file from the
alert message (`slack_file` image block) gives the Grafana look with the graph inside the box.

Use a **public** channel such as `#alert-graphs`, so every workspace member can see the graphs, and
mute it. Do not delete messages there: deleting a graph also breaks it in the alert message.

## Setup

1. **Slack app.** <https://api.slack.com/apps> → Create New App → From scratch.
   - OAuth & Permissions → Bot Token Scopes: `chat:write`, `files:write`.
   - App Home → App display name and icon (that is the name shown on alerts).
   - Install to Workspace, copy the Bot User OAuth Token (`xoxb-...`).
2. **Channels.** Invite the bot to every alert channel and to the image channel
   (`/invite @your-bot`). Copy the channel IDs (channel details → bottom, `C0...`), not names.
3. **Grafana token.** Administration → Users and access → Service accounts → add one with role
   **Viewer**, add a token (`glsa_...`).
4. **HMAC key.** Generate one key and give it to both sides:

   ```bash
   openssl rand -hex 32
   ```

   - Grafana: environment variable `SLACK_RELAY_HMAC_SECRET` (the profiles load it from the
     `grafana-env` Secret through `envFromSecrets`).
   - Relay: key `hmac-secret` of its Secret.

5. **Relay Secret** in Grafana's namespace (keys as in `examples/secrets.example.yaml`):

   ```bash
   kubectl -n monitoring create secret generic grafana-slack-relay \
     --from-literal=slack-bot-token='xoxb-...' \
     --from-literal=grafana-token='glsa_...' \
     --from-literal=hmac-secret='<the hex key>' \
     --from-literal=image-channel='C0...' \
     --from-literal=channel-default='C0...' \
     --from-literal=channel-oncall='C0...'
   ```

   The chart mounts the tokens and the key as read-only files (mode 0440, group = the relay's GID); they are never
   environment variables of the relay.

6. **Image.** `ghcr.io/high-po/grafana-starter-pack/slack-relay:<chart appVersion>` is built by
   `.github/workflows/slack-relay-image.yml` from `slack-relay-v*` tags (amd64 + arm64, SBOM and
   provenance attached). To build your own:

   ```bash
   docker build -f crates/slack-relay/Dockerfile -t registry.example.com/slack-relay:0.4.1 .
   ```

7. **Install** the add-on chart (`profiles/*/values-starter-pack.yaml`). `grafana.url` must be the
   in-cluster Grafana Service URL.

## Testing

- Contact points → `slack-default` → Test sends a signed test payload without `panelURL`: text only.
- For a graph, create a rule that always fires (`vector(1) > 0`) with the annotations
  `__dashboardUid__: alert-snapshots` and `__panelId__: <any panel id of that dashboard>`, wait
  for the message, delete the rule.
- `kubectl -n monitoring logs deploy/starter-slack-relay` prints one JSON line per request:
  `{"msg":"sent","channel":"default","status":"firing","alerts":1,"images":1,"attempts":1,...}` or
  `{"msg":"rejected","status":401,"reason":"signature_mismatch",...}`. Request bodies, tokens and
  URLs are never logged.

## Configuration

Everything is a `RELAY_*` environment variable. The relay refuses to start on a missing required
value, a value outside its range, an unknown `RELAY_*` variable (typos), a secret given both inline
and as a file, or any command-line argument. The chart sets the first block; others go into
`slackRelay.settings`.

| Variable | Default | Range / values |
|---|---|---|
| `RELAY_GRAFANA_URL` | required | `http(s)://host[:port][/path]`, no credentials, query or fragment |
| `RELAY_GRAFANA_TOKEN[_FILE]` | required | `glsa_` + `[A-Za-z0-9_]`, 20-200 bytes |
| `RELAY_SLACK_BOT_TOKEN[_FILE]` | required | `xoxb-` + `[A-Za-z0-9-]`, 20-255 bytes |
| `RELAY_HMAC_SECRET[_FILE]` | required | 32-512 printable ASCII bytes |
| `RELAY_CHANNEL_<NAME>` | at least one | Slack channel ID; `<NAME>` upper case, `_` → route `/send/<name>` with `-` |
| `RELAY_IMAGE_CHANNEL` | unset (no graphs) | Slack channel ID |
| `RELAY_LISTEN_ADDR` | `0.0.0.0:8080` | `ip:port` |
| `RELAY_RENDER_TZ` | `UTC` | IANA zone |
| `RELAY_RENDER_FROM` | `now-3h` | `now-<1-4 digits><m\|h\|d>` |
| `RELAY_RENDER_WIDTH` / `_HEIGHT` | 1000 / 500 | 200-3000 / 100-2000 (image renderer v5 never renders below 1000×500; smaller requests come back at that size) |
| `RELAY_RENDER_THEME` | `dark` | `dark`, `light` |
| `RELAY_RENDER_DASHBOARDS` | `alert-snapshots` | 1-16 comma-separated dashboard uids that may be rendered |
| `RELAY_MAX_IMAGES` | 4 | 0-10 per message |
| `RELAY_MAX_ALERTS` | 100 | 1-1000 alerts per webhook |
| `RELAY_MAX_BODY_BYTES` | 1048576 | 4096-8388608 |
| `RELAY_MAX_IMAGE_BYTES` | 10485760 | 1024-33554432 |
| `RELAY_MAX_CONNECTIONS` | 64 | 1-1024 concurrent connections |
| `RELAY_HEADER_READ_TIMEOUT_SECONDS` | 10 | 1-60 |
| `RELAY_REQUEST_DEADLINE_SECONDS` | 25 | 5-120 (keep it short so Grafana gets an answer and retries on 5xx) |
| `RELAY_UPSTREAM_TIMEOUT_SECONDS` | 15 | 1-60 per call to Grafana or Slack |
| `RELAY_SIGNATURE_MAX_SKEW_SECONDS` | 300 | 10-900 |
| `RELAY_REPLAY_CACHE_SIZE` | 4096 | 16-65536 signatures remembered |
| `RELAY_POST_RETRY_ATTEMPTS` | 8 | 1-20 (only for Slack's "file still processing") |
| `RELAY_POST_RETRY_DELAY_MS` | 2000 | 100-10000 |
| `RELAY_UNKNOWN_FIELDS` | `reject` | `reject`, `ignore` (webhook fields the relay does not know) |
| `RELAY_ON_RENDER_FAILURE` | `skip` | `skip` (send without that graph), `fail` (502, Grafana retries) |
| `RELAY_ON_IMAGE_POST_FAILURE` | `text-only` | `text-only`, `fail` |
| `RELAY_LOG_LEVEL` | `info` | `error`, `warn`, `info`, `debug` |

`RELAY_UNKNOWN_FIELDS=reject` is the strict default: if a Grafana upgrade adds a webhook field, the
relay answers 400 (logged as `payload_unknown_field`) until the relay is updated or the policy is
switched to `ignore`. Watch for it when upgrading Grafana.

## HTTP interface

| Request | Answer |
|---|---|
| `GET /healthz` | 200 |
| `POST /send/<name>`, signed, valid | 204 |
| unknown path / channel | 404 |
| wrong method | 405 with `Allow` |
| query string, absolute-form URI, missing or repeated `Content-Length`, `Transfer-Encoding`, invalid payload | 400 |
| missing, malformed, stale, mismatched or replayed signature | 401 |
| body over `RELAY_MAX_BODY_BYTES` | 413 |
| content type other than `application/json` | 415 |
| deadline exceeded, replay cache full | 503 |
| Slack or Grafana failure | 502 |

Bodies are fixed strings: nothing from the request is reflected.

## Troubleshooting

| Log `reason` | Cause |
|---|---|
| `signature_header_missing` | the contact point has no `hmacConfig` (old provisioning files) or the caller is not Grafana |
| `signature_mismatch` | `SLACK_RELAY_HMAC_SECRET` in Grafana and `hmac-secret` in the relay Secret differ; a trailing newline counts (Grafana uses the value verbatim), so create both with `--from-literal` or `printf` rather than from a file that ends with a newline |
| `timestamp_out_of_window` | clock skew between nodes larger than `RELAY_SIGNATURE_MAX_SKEW_SECONDS` |
| `payload_unknown_field` | Grafana sends a field this relay version does not know (see above) |
| `panel_dashboard_not_allowed` | a rule points at a dashboard missing from `RELAY_RENDER_DASHBOARDS` |
| `not_in_channel` | the bot is not a member of that channel (or of the image channel) |
| `graph_skipped` with `grafana_render_status` | wrong `grafana-token`, or the image renderer is down |
| `graph_skipped` with `grafana_render_not_expected_png` | the renderer returned an error image or another size |
| alert sent twice | Grafana replicas are not clustered: check `ha_peers` and the gossip NetworkPolicy |
| pod exits at start | the first log line names the variable that is missing or invalid |
