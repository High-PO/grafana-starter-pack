//! Outbound HTTP: HTTP/1.1 only, rustls with the ring provider and bundled Mozilla roots,
//! no proxies, no redirects, a timeout on every call and a size limit on every response.

mod body;
mod client;
mod tls;

pub(crate) use client::{Outbound, Reply, Scheme};
