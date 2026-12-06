//! Fixed response bodies: nothing from the request is reflected.

use bytes::Bytes;
use http::{Response, StatusCode, header};
use http_body_util::Full;

use crate::error::RequestError;

fn plain(status: StatusCode, text: &'static str) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from_static(text.as_bytes())));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    let _ = headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    let _ = headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    let _ = headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    response
}

pub(super) fn ok() -> Response<Full<Bytes>> {
    plain(StatusCode::OK, "ok\n")
}

pub(super) fn no_content() -> Response<Full<Bytes>> {
    let mut response = plain(StatusCode::NO_CONTENT, "");
    let _ = response.headers_mut().remove(header::CONTENT_TYPE);
    response
}

pub(super) fn error(err: &RequestError) -> Response<Full<Bytes>> {
    let status = err.status();
    let text = status.canonical_reason().unwrap_or("error");
    let mut response = plain(status, "");
    *response.body_mut() = Full::new(Bytes::from(format!("{text}\n")));
    if let RequestError::MethodNotAllowed(allow) = err {
        let _ = response
            .headers_mut()
            .insert(header::ALLOW, header::HeaderValue::from_static(allow));
    }
    response
}
