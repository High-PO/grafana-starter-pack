//! One request: route → check headers → read body → handler, all within the request deadline,
//! followed by one access-log line.

use bytes::Bytes;
use http::{Request, Response};
use http_body_util::Full;
use hyper::body::Incoming;

use super::router::{Route, route};
use super::{request, response};
use crate::app::App;
use crate::error::RequestError;
use crate::handler::{self, Sent};
use crate::log::{Field, Level};

enum Outcome {
    Health,
    Sent(Sent),
}

async fn run(app: &App, req: Request<Incoming>) -> Result<(Outcome, Option<String>), RequestError> {
    let (parts, body) = req.into_parts();
    match route(&parts.method, &parts.uri)? {
        Route::Health => Ok((Outcome::Health, None)),
        Route::Send(name) => {
            let max = app.cfg.limits.max_body_bytes;
            let declared = request::check_headers(&parts.headers, max)?;
            let bytes: Bytes = request::read_body(body, declared, max).await?;
            let sent = handler::send(app, &name, &parts.headers, &bytes).await?;
            Ok((Outcome::Sent(sent), Some(name.as_str().to_owned())))
        }
    }
}

fn log_outcome(app: &App, result: &Result<(Outcome, Option<String>), RequestError>) {
    match result {
        Ok((Outcome::Health, _)) => {}
        Ok((Outcome::Sent(s), channel)) => app.log.info(
            "sent",
            &[
                ("channel", Field::Str(channel.as_deref().unwrap_or(""))),
                ("status", Field::Str(s.status.as_str())),
                ("alerts", Field::Num(u64::try_from(s.alerts).unwrap_or(u64::MAX))),
                ("images", Field::Num(u64::try_from(s.images).unwrap_or(u64::MAX))),
                ("attempts", Field::Num(s.attempts.into())),
            ],
        ),
        Err(err) => {
            let level = if err.status().is_server_error() {
                Level::Error
            } else {
                Level::Warn
            };
            app.log.log(
                level,
                "rejected",
                &[
                    ("status", Field::Num(err.status().as_u16().into())),
                    ("reason", Field::Str(err.reason())),
                ],
            );
        }
    }
}

pub(super) async fn handle(app: &App, req: Request<Incoming>) -> Response<Full<Bytes>> {
    let result = tokio::time::timeout(app.cfg.limits.request_deadline, run(app, req))
        .await
        .unwrap_or(Err(RequestError::Deadline));
    log_outcome(app, &result);
    match result {
        Ok((Outcome::Health, _)) => response::ok(),
        Ok((Outcome::Sent(_), _)) => response::no_content(),
        Err(err) => response::error(&err),
    }
}
