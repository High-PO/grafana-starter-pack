use crate::build::Bundle;
use crate::error::{Error, Result};
use crate::notification::HMAC_SECRET_ENV;

/// Grafana expands `$NAME` / `${NAME}` in provisioning files. The only `$` allowed is the HMAC
/// secret reference; anything else would silently corrupt a template.
fn contains_forbidden_dollar(text: &str) -> bool {
    text.replace(HMAC_SECRET_ENV, "").contains('$')
}

pub(super) fn check(bundle: &Bundle) -> Result<()> {
    for (name, file) in &bundle.files {
        if contains_forbidden_dollar(&serde_json::to_string(file)?) {
            return Err(Error::ForbiddenDollar { file: name.clone() });
        }
    }
    if serde_json::to_string(&bundle.dashboard)?.contains('$') {
        return Err(Error::ForbiddenDollar {
            file: "dashboard".to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::contains_forbidden_dollar;

    #[test]
    fn only_the_secret_reference_is_allowed() {
        assert!(!contains_forbidden_dollar("secret: $SLACK_RELAY_HMAC_SECRET"));
        assert!(contains_forbidden_dollar("{{ $labels.x }}"));
        assert!(contains_forbidden_dollar("$SLACK_RELAY_HMAC_SECRET_OTHER $X"));
    }
}
