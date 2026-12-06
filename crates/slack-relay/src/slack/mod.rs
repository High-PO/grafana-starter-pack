//! Slack Web API: a fixed set of three methods, nothing else can be called.

mod api;
mod error_code;
mod file_id;
mod method;
mod multipart;
mod post;
mod upload;
mod upload_url;

pub(crate) use api::SlackApi;
pub(crate) use file_id::FileId;
pub(crate) use post::{PostOutcome, post_with_retry};
pub(crate) use upload::upload_png;
