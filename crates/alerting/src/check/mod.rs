//! Consistency checks on the finished bundle. Generation fails on the first violation, so a
//! broken file can never be written.

mod dollar;
mod receivers;
mod snapshots;
mod uniqueness;

use crate::build::Bundle;
use crate::error::Result;

pub(crate) fn all(bundle: &Bundle) -> Result<()> {
    uniqueness::check(bundle)?;
    receivers::check(bundle)?;
    snapshots::check(bundle)?;
    dollar::check(bundle)
}
