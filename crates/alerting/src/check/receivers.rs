use std::collections::BTreeSet;

use crate::build::Bundle;
use crate::error::{Error, Result};

/// Every policy and route points at a contact point that exists.
pub(super) fn check(bundle: &Bundle) -> Result<()> {
    let known: BTreeSet<&str> = bundle
        .files
        .values()
        .flat_map(|f| &f.contact_points)
        .map(|cp| cp.name.as_str())
        .collect();
    for policy in bundle.files.values().flat_map(|f| &f.policies) {
        let routed = std::iter::once(policy.receiver.as_str())
            .chain(policy.routes.iter().map(|r| r.receiver.as_str()));
        for receiver in routed {
            if !known.contains(receiver) {
                return Err(Error::UnknownReceiver(receiver.to_owned()));
            }
        }
    }
    Ok(())
}
