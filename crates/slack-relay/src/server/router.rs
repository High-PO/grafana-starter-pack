//! Exactly two routes. Everything else is 404, wrong methods are 405, query strings are 400.

use http::{Method, Uri};

use crate::config::ChannelName;
use crate::error::RequestError;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Route {
    Health,
    Send(ChannelName),
}

pub(super) fn route(method: &Method, uri: &Uri) -> Result<Route, RequestError> {
    if uri.scheme().is_some() || uri.authority().is_some() {
        return Err(RequestError::BadRequest("absolute_form_not_allowed"));
    }
    if uri.query().is_some() {
        return Err(RequestError::BadRequest("query_not_allowed"));
    }
    let path = uri.path();
    if path == "/healthz" {
        return if method == Method::GET {
            Ok(Route::Health)
        } else {
            Err(RequestError::MethodNotAllowed("GET"))
        };
    }
    let Some(name) = path.strip_prefix("/send/") else {
        return Err(RequestError::NotFound);
    };
    let name = ChannelName::parse(name).ok_or(RequestError::NotFound)?;
    if method == Method::POST {
        Ok(Route::Send(name))
    } else {
        Err(RequestError::MethodNotAllowed("POST"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(m: &Method, u: &str) -> Result<Route, RequestError> {
        route(m, &u.parse().unwrap())
    }

    #[test]
    fn routes() {
        assert_eq!(r(&Method::GET, "/healthz"), Ok(Route::Health));
        assert_eq!(
            r(&Method::POST, "/send/default"),
            Ok(Route::Send(ChannelName::parse("default").unwrap()))
        );
        assert_eq!(
            r(&Method::POST, "/healthz"),
            Err(RequestError::MethodNotAllowed("GET"))
        );
        assert_eq!(
            r(&Method::GET, "/send/default"),
            Err(RequestError::MethodNotAllowed("POST"))
        );
        assert_eq!(
            r(&Method::POST, "/send/default?x=1"),
            Err(RequestError::BadRequest("query_not_allowed"))
        );
        for bad in [
            "/",
            "/send/",
            "/send/../x",
            "/send/a/b",
            "/send/UPPER",
            "/send/%2e%2e",
            "/healthz/",
        ] {
            assert_eq!(
                r(&Method::POST, bad).unwrap_err().status().as_u16() / 100,
                4,
                "{bad}"
            );
        }
        assert!(r(&Method::POST, "http://evil/send/default").is_err());
    }
}
