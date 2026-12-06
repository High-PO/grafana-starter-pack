//! The signed Unix timestamp: 1-12 ASCII digits, no sign, no leading zero.

use std::time::Duration;

pub(super) fn parse(raw: &str) -> Option<u64> {
    let ok = (1..=12).contains(&raw.len())
        && raw.bytes().all(|b| b.is_ascii_digit())
        && !(raw.len() > 1 && raw.starts_with('0'));
    if ok { raw.parse().ok() } else { None }
}

pub(super) fn within(ts: u64, now: u64, skew: Duration) -> bool {
    ts.abs_diff(now) <= skew.as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(parse("1700000000"), Some(1_700_000_000));
        for bad in ["", "-1", "+1", "01", "1.5", "1e3", " 1", "1234567890123"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn window() {
        let s = Duration::from_secs(300);
        assert!(within(1000, 1300, s));
        assert!(within(1300, 1000, s));
        assert!(!within(1000, 1301, s));
    }
}
