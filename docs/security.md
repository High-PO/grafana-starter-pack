# Security design

This page lists what the Rust components (`crates/slack-relay`, `crates/alerting`) defend
against and how. No software can be proven free of vulnerabilities; the goal is that every input
has one intended path, everything else is an error, and new advisories in dependencies fail CI.

## Threat model

| Asset | Threat |
|---|---|
| Slack bot token, Grafana token | theft through logs, redirects, a spoofed upload host, memory dumps, environment listings |
| Slack channels | spoofed or replayed alerts, mention/link injection through label values |
| The relay process | memory corruption, panics, resource exhaustion, request smuggling |
| The cluster network | the relay used as a proxy to reach internal services (SSRF) |
| The build | compromised or unmaintained dependencies, moved tags, mutable base images |

## Memory and function-level safety

| Control | Where |
|---|---|
| `unsafe_code = "forbid"` in both crates | `Cargo.toml` `[workspace.lints]` |
| No `unwrap`, `expect`, `panic!`, `todo!`, `unreachable!`, slice indexing, string slicing | clippy lints set to `deny` |
| No unchecked arithmetic or lossy casts (`arithmetic_side_effects`, `as_conversions`, `cast_*`) | clippy lints; checked operations everywhere (CRC, dates, grid positions, retry counters) |
| `overflow-checks = true` in release builds | `[profile.release]` |
| `panic = "abort"` in release builds: a dependency panic stops the process (Kubernetes restarts it) instead of unwinding through half-finished state | `[profile.release]` |
| Every error is a typed enum; messages are fixed strings, never request data or secrets | `error.rs` |
| Warnings are errors in CI (`clippy -D warnings`, `cargo fmt --check`) | `.github/workflows/ci.yml` |

## Inbound HTTP (relay)

| Attack class | Control |
|---|---|
| HTTP/2 rapid reset (CVE-2023-44487), CONTINUATION flood (CVE-2024-27316 class, RUSTSEC-2024-0332) | HTTP/1.1 only; the `h2` crate is banned in `deny.toml` |
| Request smuggling (CL/TE desync) | `Transfer-Encoding` rejected; exactly one numeric `Content-Length` required; body length must equal it |
| Slowloris / idle connections | header read timeout, 10-minute connection lifetime cap, `RELAY_MAX_CONNECTIONS` (excess connections are closed) |
| Oversized requests | `Content-Length` checked before reading; body read through a hard limit; max 32 headers, 16 KiB read buffer |
| Slow handlers | request deadline (`RELAY_REQUEST_DEADLINE_SECONDS`), per-call upstream timeout |
| Path tricks | exactly two routes; channel names `[a-z0-9-]`; query strings and absolute-form URIs rejected |
| Reflected content | response bodies are fixed strings; `nosniff`, `no-store` |

## Webhook authenticity

| Attack | Control |
|---|---|
| Spoofed webhook from inside the cluster | HMAC-SHA256 (Grafana `hmacConfig`) over `"<timestamp>:<body>"`; the key is never in Git or a ConfigMap; NetworkPolicy as a second layer |
| Replay of a captured request | timestamp within ±`RELAY_SIGNATURE_MAX_SKEW_SECONDS`; accepted signatures are remembered for the window; a full cache refuses new requests (fail closed) instead of forgetting |
| Timing side channel | constant-time verification (`aws_lc_rs::hmac::verify`) |
| Parser attacks on unauthenticated input | the signature is verified **before** the JSON is parsed |
| Malformed signature headers | exactly one header each; timestamp 1-12 digits without sign or leading zero; signature exactly 64 lower-case hex digits |

## Payload validation

- JSON depth is limited by `serde_json` (128); the body size by `RELAY_MAX_BODY_BYTES`.
- Field names must be exactly those Grafana sends (`RELAY_UNKNOWN_FIELDS=reject`).
- `status` is `firing` or `resolved`; 1..`RELAY_MAX_ALERTS` alerts; title ≤ 1000 characters without
  control characters; message ≤ 40000 characters (only `\n`, `\t` allowed as control characters).
- `generatorURL`: absolute `http(s)`, no credentials, no whitespace or `< > | " \`, ≤ 2048 characters.
- `panelURL`: only `<root>/d/<uid>[/<slug>]?orgId=1&viewPanel=<id>`; uid `[A-Za-z0-9_-]{1,40}`,
  id 1-999999999 without leading zeros, `viewPanel` exactly once, no other query keys, no fragment.

## Outbound calls (SSRF and token safety)

| Risk | Control |
|---|---|
| Rendering arbitrary dashboards / internal URLs | render URLs are built from the configured Grafana base with escaped path segments; only uids in `RELAY_RENDER_DASHBOARDS` |
| Following a redirect to an attacker (token forwarding) | redirects are never followed (hyper client without redirect support) |
| Proxy environment variables | ignored: no proxy support is compiled in |
| Upload URL from Slack's answer pointing elsewhere | must be `https://files.slack.com/...`, no credentials, no port, no fragment; the upload request carries no token |
| Oversized or wrong answers | every response is read through a size limit; Grafana renders must be `200 image/png` with a PNG IHDR at least the requested size and at most 8192×8192 per side (the renderer enlarges small requests, never shrinks them); Slack answers must be `200 application/json` with `ok: true` |
| Arbitrary Slack API calls | three fixed methods only |
| Slack error strings in logs | reduced to `[a-z_]{1,64}` or `unrecognized_error` |
| Weak TLS | rustls (memory-safe TLS), TLS 1.2/1.3 only, aws-lc-rs provider with **X25519MLKEM768** post-quantum hybrid key exchange preferred, bundled Mozilla roots; no OpenSSL |

## Output safety (Slack)

- All webhook text is escaped (`& < >`), so a label value such as `<!channel>` or `<https://evil|ok>`
  is shown literally and cannot ping a channel or hide a link.
- The only link is the validated `generatorURL`; its label escapes `|`.
- Text is truncated on character boundaries without splitting an `&…;` entity; `link_names` is off.

## Secrets

- Read from files mounted read-only with mode 0440, group-owned by the relay's non-root GID (`RELAY_*_FILE`); inline variables are supported
  for local runs but not used by the chart. Setting both is an error.
- Format-checked on load (`xoxb-`, `glsa_`, HMAC length and charset), so a wrong secret fails at start-up.
- Kept in `Zeroizing` buffers (wiped on drop), printed as `[redacted]`, sent with HTTP headers marked
  sensitive.
- Logs contain only static messages, counts, status codes and sanitised reason codes. Request
  bodies, URLs, tokens and Slack/Grafana response bodies are never logged. Log values are JSON-encoded,
  so control characters cannot forge log lines (the ANSI-escape injection class of RUSTSEC-2025-0055
  does not apply: no `tracing-subscriber`).

## Configuration strictness

- Unknown `RELAY_*` variables, out-of-range numbers (`+1`, ` 4`, `1e3` are rejected), empty values,
  invalid UTF-8 and command-line arguments stop the process before it listens.
- The chart disables Kubernetes service links so no `*_SERVICE_HOST` variable can collide with the
  `RELAY_` prefix, and refuses `slackRelay.settings` keys that are not `RELAY_*` or that it manages itself.
- `starter-alerting` accepts each flag once, validates every value, writes only into real
  directories (symlinks are refused), removes only regular `*.json` files, and writes atomically.

## Supply chain

| Control | Where |
|---|---|
| `Cargo.lock` committed, `--locked` builds | CI, Dockerfile |
| Toolchain pinned (`rust-toolchain.toml`, 1.100.1) | repo root |
| `cargo deny check all`: every RUSTSEC advisory including **unmaintained, unsound and yanked** crates fails CI; crates.io only; licence allow-list; `openssl`, `native-tls`, `ring`, `h2` banned | `deny.toml`, CI `supply-chain` job |
| Minimal dependency set: tokio, hyper, hyper-util, hyper-rustls, rustls, aws-lc-rs, webpki-roots, serde, serde_json, url, zeroize, bytes, http, http-body-util | `Cargo.toml` |
| GitHub Actions pinned to full commit SHAs; `persist-credentials: false`; least-privilege `permissions` | `.github/workflows/` |
| Base images pinned by digest (`rust:1.100.1-alpine3.22`, `distroless/static-debian12:nonroot`) | `crates/slack-relay/Dockerfile` |
| Image published with SBOM and provenance attestations | `slack-relay-image.yml` |
| PromQL checked with Prometheus' own `promtool` instead of a third-party parser (the previous candidate pulled in the unmaintained `chrono`, RUSTSEC-2026-0543) | CI `rust` job |

## Runtime hardening (chart)

Non-root UID 65532, read-only root filesystem, all capabilities dropped, no privilege escalation,
seccomp `RuntimeDefault`, no service account token, no service links, distroless image without a
shell, NetworkPolicy that only admits Grafana pods, resource limits.

## Residual risks

- **aws-lc is C code.** It is the crypto library of rustls' default provider and widely audited, but
  it is not memory-safe Rust. `ring` (also partly C/assembly) was the alternative; rustls deprecated it
  for lacking post-quantum key exchange.
- **New advisories.** A dependency can become vulnerable after release. CI runs `cargo deny` on every
  push; rebuild and redeploy when it fails.
- **Grafana holds the HMAC key.** Anyone who can read Grafana's environment can sign webhooks.
- **The image channel is public in the workspace** by design (graphs must be visible); do not put
  sensitive data in panel titles or legends.
- **Strict field checking vs. Grafana upgrades.** A new webhook field makes the relay answer 400
  until it is updated (or `RELAY_UNKNOWN_FIELDS=ignore`).

Report security issues privately through GitHub's "Report a vulnerability" on the repository.
