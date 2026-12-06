# Base images are pinned by digest; bump them deliberately.
# slack-relay: static musl binary on distroless (no shell, no package manager), non-root.
# Build from the repository root:  docker build -f crates/slack-relay/Dockerfile .
FROM rust:1.100.1-alpine3.22@sha256:419cec9d3164c20ff947f01dc63ac3f0c826d8dadb04946099353b05526ebfb5 AS build
RUN apk add --no-cache musl-dev cmake perl make
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release --locked -p slack-relay \
 && cp target/release/slack-relay /slack-relay

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab
COPY --from=build /slack-relay /slack-relay
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/slack-relay"]
