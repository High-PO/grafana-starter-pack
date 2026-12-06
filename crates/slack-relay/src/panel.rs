//! `panelURL` → (dashboard uid, panel id). Only the exact shape Grafana produces is accepted:
//! `<root>/d/<uid>[/<slug>]?orgId=1&viewPanel=<id|panel-id>`.

use url::Url;

use crate::config::DashboardUid;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PanelRef {
    pub(crate) dashboard_uid: DashboardUid,
    pub(crate) panel_id: u32,
}

const MAX_PANEL_ID: u32 = 999_999_999;
const ALLOWED_QUERY_KEYS: &[&str] = &["orgId", "viewPanel", "from", "to"];

fn panel_id(raw: &str) -> Option<u32> {
    let digits = raw.strip_prefix("panel-").unwrap_or(raw);
    let ok = (1..=9).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0');
    let id: u32 = if ok { digits.parse().ok()? } else { return None };
    (1..=MAX_PANEL_ID).contains(&id).then_some(id)
}

fn dashboard_uid(url: &Url) -> Option<DashboardUid> {
    let segments: Vec<&str> = url.path_segments()?.collect();
    let position = segments.iter().position(|s| *s == "d")?;
    let uid = segments.get(position.checked_add(1)?)?;
    // Optional slug after the uid, nothing after that.
    if segments.len() > position.checked_add(3)? {
        return None;
    }
    DashboardUid::parse(uid)
}

fn query_panel_id(url: &Url) -> Option<u32> {
    let mut view_panel = None;
    for (key, value) in url.query_pairs() {
        if !ALLOWED_QUERY_KEYS.contains(&key.as_ref()) {
            return None;
        }
        match key.as_ref() {
            "orgId" if value != "1" => return None,
            "viewPanel" if view_panel.is_some() => return None,
            "viewPanel" => view_panel = Some(panel_id(&value)?),
            _ => {}
        }
    }
    view_panel
}

pub(crate) fn parse_panel_url(raw: &str) -> Option<PanelRef> {
    if raw.len() > 2048 {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.fragment().is_some() || !url.username().is_empty() {
        return None;
    }
    Some(PanelRef {
        dashboard_uid: dashboard_uid(&url)?,
        panel_id: query_panel_id(&url)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_grafana_shapes() {
        let p = parse_panel_url("https://g.example/d/alert-snapshots?orgId=1&viewPanel=675532").unwrap();
        assert_eq!(
            (p.dashboard_uid.as_str(), p.panel_id),
            ("alert-snapshots", 675_532)
        );
        let p = parse_panel_url("https://g.example/sub/d/alert-snapshots/slug?orgId=1&viewPanel=panel-12")
            .unwrap();
        assert_eq!(p.panel_id, 12);
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "",
            "https://g.example/d/x",
            "https://g.example/alerting/list?viewPanel=3",
            "https://g.example/d/x?viewPanel=0",
            "https://g.example/d/x?viewPanel=007",
            "https://g.example/d/x?viewPanel=1&viewPanel=2",
            "https://g.example/d/x?viewPanel=1&orgId=2",
            "https://g.example/d/x?viewPanel=1&evil=1",
            "https://g.example/d/x/slug/extra?viewPanel=1",
            "https://g.example/d/x%2F..?viewPanel=1",
            "https://g.example/d/x?viewPanel=1#f",
            "file:///d/x?viewPanel=1",
            "https://g.example/d/x?viewPanel=4294967296",
        ] {
            assert!(parse_panel_url(bad).is_none(), "{bad}");
        }
    }
}
