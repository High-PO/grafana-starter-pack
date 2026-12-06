//! Slack error codes are `snake_case` words. Anything else is replaced before it is logged.

pub(super) fn sanitize(raw: Option<&str>) -> String {
    match raw {
        Some(code)
            if (1..=64).contains(&code.len())
                && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') =>
        {
            code.to_owned()
        }
        Some(_) => "unrecognized_error".to_owned(),
        None => "missing_error".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    #[test]
    fn codes() {
        assert_eq!(sanitize(Some("not_in_channel")), "not_in_channel");
        assert_eq!(sanitize(Some("x\n{\"level\":\"error\"}")), "unrecognized_error");
        assert_eq!(sanitize(None), "missing_error");
    }
}
