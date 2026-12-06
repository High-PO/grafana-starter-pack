/// Slack file id: `F` followed by 6-32 of `[A-Z0-9]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileId(String);

impl FileId {
    pub(super) fn parse(raw: &str) -> Option<Self> {
        let rest = raw.strip_prefix('F')?;
        let ok = (6..=32).contains(&rest.len())
            && rest.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        ok.then(|| Self(raw.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::FileId;

    #[test]
    fn ids() {
        assert!(FileId::parse("F0123ABCD").is_some());
        assert!(FileId::parse("F01").is_none());
        assert!(FileId::parse("f0123abcd").is_none());
        assert!(FileId::parse("F0123\"ABC").is_none());
    }
}
