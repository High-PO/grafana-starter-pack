//! Character-level validators shared by settings and rules. No regex engine is involved.

/// Grafana uid: 1..=40 of `[A-Za-z0-9_-]`.
pub(crate) fn is_uid(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A value that is safe inside a PromQL double-quoted label matcher: no quote, backslash,
/// control character or anything outside a conservative charset.
pub(crate) fn is_label_value(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':' | b'/'))
}

/// A Grafana folder title: printable, no path separators, no `$`.
pub(crate) fn is_folder_title(s: &str) -> bool {
    let len = s.chars().count();
    (1..=100).contains(&len)
        && s.trim() == s
        && s.chars()
            .all(|c| !c.is_control() && !matches!(c, '/' | '\\' | '$'))
}

/// A Grafana/Prometheus duration such as `0s`, `5m`, `24h`.
pub(crate) fn is_duration(s: &str) -> bool {
    let Some((digits, unit)) = s.split_at_checked(s.len().saturating_sub(1)) else {
        return false;
    };
    (1..=4).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && matches!(unit, "s" | "m" | "h")
}

/// Label name: `[a-zA-Z_][a-zA-Z0-9_]*`, at most 64 bytes.
pub(crate) fn is_label_name(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else { return false };
    s.len() <= 64
        && (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uid() {
        assert!(is_uid("platform-node-cpu-high"));
        assert!(!is_uid(""));
        assert!(!is_uid(&"a".repeat(41)));
        assert!(!is_uid("a b"));
        assert!(!is_uid("ü"));
    }

    #[test]
    fn label_value() {
        assert!(is_label_value("node-exporter"));
        assert!(!is_label_value("a\"b"));
        assert!(!is_label_value("a\\b"));
        assert!(!is_label_value("a\nb"));
        assert!(!is_label_value(""));
    }

    #[test]
    fn folder() {
        assert!(is_folder_title("Platform Alerts"));
        assert!(!is_folder_title(" padded"));
        assert!(!is_folder_title("a/b"));
        assert!(!is_folder_title("$HOME"));
        assert!(!is_folder_title(""));
    }

    #[test]
    fn duration() {
        for ok in ["0s", "5m", "24h", "1000h"] {
            assert!(is_duration(ok), "{ok}");
        }
        for bad in ["", "m", "5", "5d", "-5m", "10000h", "5 m", "５m"] {
            assert!(!is_duration(bad), "{bad}");
        }
    }

    #[test]
    fn label_name() {
        assert!(is_label_name("severity"));
        assert!(is_label_name("_x1"));
        assert!(!is_label_name("1x"));
        assert!(!is_label_name("a-b"));
        assert!(!is_label_name(""));
    }
}
