use std::collections::BTreeSet;

use crate::build::Bundle;
use crate::error::{Error, Result};

/// Rule uids and titles are unique across all groups.
pub(super) fn check(bundle: &Bundle) -> Result<()> {
    let mut uids = BTreeSet::new();
    let mut titles = BTreeSet::new();
    for rule in bundle
        .files
        .values()
        .flat_map(|f| &f.groups)
        .flat_map(|g| &g.rules)
    {
        if !uids.insert(rule.uid.as_str()) {
            return Err(Error::DuplicateUid(rule.uid.clone()));
        }
        if !titles.insert(rule.title.as_str()) {
            return Err(Error::DuplicateTitle(rule.title.clone()));
        }
    }
    Ok(())
}
