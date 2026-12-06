//! Calls to Grafana: panel rendering and the version shown in the footer.

mod png;
pub(crate) mod render;
mod version;

pub(crate) use render::render;
pub(crate) use version::VersionCache;
