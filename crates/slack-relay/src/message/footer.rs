use serde_json::{Value, json};

use crate::clock;

/// Same icon Grafana's own Slack notifications use.
const ICON_URL: &str = "https://grafana.com/static/assets/img/fav32.png";

/// `[icon] Grafana v13.3.2 | <local time>`; Slack renders the date in each reader's time zone.
pub(super) fn block(version: Option<&str>, now: u64) -> Value {
    let label = version.map_or_else(|| "Grafana".to_owned(), |v| format!("Grafana v{v}"));
    let fallback = clock::rfc3339(now).unwrap_or_default();
    json!({
        "type": "context",
        "elements": [
            { "type": "image", "image_url": ICON_URL, "alt_text": "Grafana" },
            { "type": "mrkdwn", "text": format!("{label} | <!date^{now}^{{date_short_pretty}} {{time}}|{fallback}>") }
        ]
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn footer() {
        let b = super::block(Some("13.3.2"), 0);
        assert_eq!(
            b["elements"][1]["text"],
            "Grafana v13.3.2 | <!date^0^{date_short_pretty} {time}|1970-01-01T00:00:00Z>"
        );
    }
}
