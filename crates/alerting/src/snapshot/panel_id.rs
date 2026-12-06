use crate::crc32;
use crate::error::{Error, Result};

const SPAN: u32 = 900_000;
const OFFSET: u32 = 100;

/// Stable panel id derived from the rule uid (`crc32(uid) % 900000 + 100`), so adding or removing
/// rules never renumbers other panels. Same formula as the previous Go generator.
pub(crate) fn panel_id(rule_uid: &str) -> Result<u32> {
    crc32::ieee(rule_uid.as_bytes())
        .checked_rem(SPAN)
        .and_then(|v| v.checked_add(OFFSET))
        .ok_or(Error::Overflow("panel id"))
}

#[cfg(test)]
mod tests {
    use super::panel_id;

    #[test]
    fn matches_previous_generator() {
        assert_eq!(panel_id("platform-target-down").unwrap(), 152_365);
        assert_eq!(panel_id("platform-container-oomkilled").unwrap(), 612_589);
    }
}
