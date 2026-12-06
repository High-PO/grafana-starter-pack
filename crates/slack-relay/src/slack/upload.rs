//! `files.getUploadURLExternal` → upload bytes → `files.completeUploadExternal` to the image channel.
//! The file must be shared to a channel or people see a broken image; it is shared to the
//! image channel, not to the alert channel, so the graph can sit inside the alert's colored box.

use bytes::Bytes;
use http::{Method as HttpMethod, Request, StatusCode, header};
use http_body_util::Full;
use serde::Deserialize;

use super::api::{Body, SlackApi};
use super::file_id::FileId;
use super::method::Method;
use super::{multipart, upload_url};
use crate::config::ChannelId;
use crate::error::UpstreamError;

#[derive(Deserialize)]
struct UploadTicket {
    upload_url: String,
    file_id: String,
}

async fn ticket(api: &SlackApi<'_>, name: &str, length: usize) -> Result<(url::Url, FileId), UpstreamError> {
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("filename", name)
        .append_pair("length", &length.to_string())
        .finish();
    let reply = api.call(Method::GetUploadUrlExternal, Body::Form(form)).await?;
    let ticket: UploadTicket =
        serde_json::from_slice(&reply.body).map_err(|_| UpstreamError::Unexpected("upload_ticket_shape"))?;
    let url = upload_url::validate(&ticket.upload_url, api.endpoints)
        .ok_or(UpstreamError::Unexpected("upload_url_rejected"))?;
    let id = FileId::parse(&ticket.file_id).ok_or(UpstreamError::Unexpected("file_id_rejected"))?;
    Ok((url, id))
}

async fn send_bytes(
    api: &SlackApi<'_>,
    url: &url::Url,
    name: &str,
    data: Bytes,
) -> Result<(), UpstreamError> {
    let (content_type, body) =
        multipart::single_file(name, &data).ok_or(UpstreamError::Unexpected("multipart"))?;
    // The pre-signed upload URL needs no token.
    let request = Request::builder()
        .method(HttpMethod::POST)
        .uri(url.as_str())
        .header(header::CONTENT_TYPE, content_type)
        .body(Full::new(Bytes::from(body)))
        .map_err(|_| UpstreamError::Unexpected("upload_request"))?;
    let reply = api.client.send(request, 64 * 1024, "slack_upload").await?;
    if reply.status == StatusCode::OK {
        Ok(())
    } else {
        Err(UpstreamError::Unexpected("slack_upload_status"))
    }
}

async fn complete(
    api: &SlackApi<'_>,
    id: &FileId,
    name: &str,
    channel: &ChannelId,
) -> Result<(), UpstreamError> {
    let body = serde_json::to_vec(&serde_json::json!({
        "files": [{ "id": id.as_str(), "title": name }],
        "channel_id": channel.as_str(),
    }))
    .map_err(|_| UpstreamError::Unexpected("complete_body"))?;
    let _reply = api.call(Method::CompleteUploadExternal, Body::Json(body)).await?;
    Ok(())
}

/// Uploads one PNG and shares it to `channel`. Returns the file id for an image block.
pub(crate) async fn upload_png(
    api: &SlackApi<'_>,
    name: &str,
    data: Bytes,
    channel: &ChannelId,
) -> Result<FileId, UpstreamError> {
    let (url, id) = ticket(api, name, data.len()).await?;
    send_bytes(api, &url, name, data).await?;
    complete(api, &id, name, channel).await?;
    Ok(id)
}
