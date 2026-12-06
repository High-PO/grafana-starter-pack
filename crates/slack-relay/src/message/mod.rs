//! The Slack message: a legacy attachment (for the colored bar) containing Block Kit blocks
//! (so graphs sit inside the bar): title link, text, graphs, "Grafana vX | time" footer.
//! All text from the webhook is escaped, so label values cannot inject mentions or links.

mod attachment;
mod escape;
mod footer;
mod truncate;

pub(crate) use attachment::{MessageParts, message};
