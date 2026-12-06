/// The only Slack API methods the relay uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    GetUploadUrlExternal,
    CompleteUploadExternal,
    PostMessage,
}

impl Method {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::GetUploadUrlExternal => "files.getUploadURLExternal",
            Self::CompleteUploadExternal => "files.completeUploadExternal",
            Self::PostMessage => "chat.postMessage",
        }
    }
}
