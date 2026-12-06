/// Grafana unit id of the snapshot panel axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Short,
    Percent,
    Ratio,
    Bytes,
    #[allow(dead_code, reason = "available for custom rules")]
    Seconds,
}

impl Unit {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Percent => "percent",
            Self::Ratio => "percentunit",
            Self::Bytes => "bytes",
            Self::Seconds => "s",
        }
    }
}
