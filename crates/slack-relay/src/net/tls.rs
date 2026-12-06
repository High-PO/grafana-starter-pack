use std::sync::Arc;

use rustls::ClientConfig;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::version::{TLS12, TLS13};

use crate::error::ConfigError;

/// TLS 1.2 / 1.3 with the aws-lc-rs provider (X25519MLKEM768 post-quantum hybrid key exchange
/// preferred) and the Mozilla root store.
pub(super) fn client_config() -> Result<ClientConfig, ConfigError> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    // ALPN is left empty here: the connector sets `http/1.1` itself (`enable_http1`) and panics
    // if the config already carries protocols.
    let config = ClientConfig::builder_with_provider(Arc::new(default_provider()))
        .with_protocol_versions(&[&TLS13, &TLS12])
        .map_err(|_| ConfigError::Internal("tls protocol versions"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(config)
}
