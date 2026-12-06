//! Cut escaped text to a character budget without splitting an `&...;` entity.

const ELLIPSIS: char = '…';

pub(super) fn escaped(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let mut cut: String = s.chars().take(keep).collect();
    if let Some(amp) = cut.rfind('&')
        && !cut.get(amp..).is_some_and(|tail| tail.contains(';'))
    {
        cut.truncate(amp);
    }
    cut.push(ELLIPSIS);
    cut
}

#[cfg(test)]
mod tests {
    use super::escaped;

    #[test]
    fn keeps_short_text() {
        assert_eq!(escaped("abc", 3), "abc");
    }

    #[test]
    fn never_splits_entities_or_chars() {
        assert_eq!(escaped("ab&amp;cd", 5), "ab…");
        assert_eq!(escaped("가나다라", 3), "가나…");
        let s = escaped(&"&lt;".repeat(1000), 2900);
        assert!(s.chars().count() <= 2900);
        assert!(s.trim_end_matches('…').ends_with(';'));
    }
}
