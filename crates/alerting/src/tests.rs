//! Whole-bundle tests. PromQL syntax is checked in CI with Prometheus' own `promtool`
//! (scripts/check-promql.py), the same parser Prometheus and Grafana use.

use crate::{build, check, settings};

#[test]
fn bundle_passes_checks() {
    let bundle = build::build(&settings::defaults()).unwrap();
    check::all(&bundle).unwrap();
    assert_eq!(bundle.files.len(), 4);
}

#[test]
fn contact_points_are_signed() {
    let bundle = build::build(&settings::defaults()).unwrap();
    let json = serde_json::to_value(&bundle.files["notifications"]).unwrap();
    for cp in json["contactPoints"].as_array().unwrap() {
        let settings = &cp["receivers"][0]["settings"];
        assert_eq!(settings["hmacConfig"]["secret"], "$SLACK_RELAY_HMAC_SECRET");
        assert_eq!(
            settings["hmacConfig"]["timestampHeader"],
            "X-Grafana-Alerting-Timestamp"
        );
        assert!(
            settings["url"]
                .as_str()
                .unwrap()
                .starts_with("__SLACK_RELAY_URL__")
        );
    }
}
