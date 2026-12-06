//! Inbound HTTP: HTTP/1.1 only (no HTTP/2: no rapid-reset / CONTINUATION-flood surface),
//! bounded connections, header read timeout, request deadline, graceful shutdown.

mod dispatch;
mod request;
mod response;
mod router;

use std::convert::Infallible;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::app::App;
use crate::log::Field;

/// Hard cap on one connection's lifetime, keep-alive included.
const MAX_CONNECTION_LIFETIME: Duration = Duration::from_secs(600);
/// hyper's minimum read buffer.
const READ_BUFFER_BYTES: usize = 16 * 1024;
const MAX_REQUEST_HEADERS: usize = 32;

async fn connection(app: Arc<App>, stream: tokio::net::TcpStream) {
    let service_app = Arc::clone(&app);
    let service = service_fn(move |req| {
        let app = Arc::clone(&service_app);
        async move { Ok::<_, Infallible>(dispatch::handle(&app, req).await) }
    });
    let conn = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(Some(app.cfg.limits.header_read_timeout))
        .max_buf_size(READ_BUFFER_BYTES)
        .max_headers(MAX_REQUEST_HEADERS)
        .keep_alive(true)
        .serve_connection(TokioIo::new(stream), service);
    if tokio::time::timeout(MAX_CONNECTION_LIFETIME, conn).await.is_err() {
        app.log.warn("connection_lifetime_exceeded", &[]);
    }
}

/// Accepts connections until `shutdown` resolves, then waits (up to the request deadline) for
/// in-flight requests.
pub(crate) async fn serve(app: Arc<App>, listener: TcpListener, shutdown: impl Future<Output = ()>) {
    let max = app.cfg.limits.max_connections;
    let permits = Arc::new(Semaphore::new(max));
    tokio::pin!(shutdown);
    loop {
        let accepted = tokio::select! {
            () = &mut shutdown => break,
            accepted = listener.accept() => accepted,
        };
        let Ok((stream, _peer)) = accepted else {
            app.log.warn("accept_failed", &[]);
            continue;
        };
        let Ok(permit) = Arc::clone(&permits).try_acquire_owned() else {
            app.log
                .warn("connection_refused", &[("reason", Field::Str("max_connections"))]);
            drop(stream);
            continue;
        };
        let app = Arc::clone(&app);
        drop(tokio::spawn(async move {
            connection(app, stream).await;
            drop(permit);
        }));
    }
    app.log.info("shutting_down", &[]);
    let all = u32::try_from(max).unwrap_or(u32::MAX);
    let drained = tokio::time::timeout(app.cfg.limits.request_deadline, permits.acquire_many(all)).await;
    app.log
        .info("stopped", &[("drained", Field::Bool(drained.is_ok()))]);
}
