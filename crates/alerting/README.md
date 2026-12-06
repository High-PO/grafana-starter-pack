# starter-alerting

Grafana alert rules, contact points, notification policy and Slack templates as Rust values,
checked and written as file-provisioning JSON for the add-on chart.

```bash
cargo test -p starter-alerting
cargo run -p starter-alerting            # from this directory: writes ../../chart/files/{alerting,dashboards}
cargo run -p starter-alerting -- --help
```

See [docs/alerting.md](../../docs/alerting.md).
