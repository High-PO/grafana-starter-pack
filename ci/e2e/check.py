#!/usr/bin/env python3
"""Grafana-side checks of the e2e test. Talks to Grafana through a port-forward on 127.0.0.1.

    check.py wait                      wait until Grafana answers
    check.py token <file>              create a Viewer service account token, write it to <file>
    check.py verify <alerting-dir>     provisioning, HA, signed webhooks, graph rendering

Secrets come from files named in the environment (ADMIN_PASSWORD_FILE, HMAC_FILE) and are
never printed.
"""
import base64
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

GRAFANA = os.environ.get("GRAFANA", "http://127.0.0.1:13000")
RELAY = "http://starter-slack-relay.monitoring.svc:8080/send/"


def secret(var):
    return pathlib.Path(os.environ[var]).read_text(encoding="utf-8").strip()


def call(method, path, body=None, auth=True):
    headers = {"Content-Type": "application/json"}
    if auth:
        token = base64.b64encode(("admin:" + secret("ADMIN_PASSWORD_FILE")).encode()).decode()
        headers["Authorization"] = "Basic " + token
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(GRAFANA + path, method=method, data=data, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode()
            return resp.status, (json.loads(raw) if raw.startswith(("{", "[")) else raw)
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode()[:300]


def eventually(what, fn, timeout=300, every=5):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        try:
            ok, last = fn()
            if ok:
                print(f"ok   {what}: {last}")
                return
        except (urllib.error.URLError, OSError, KeyError, ValueError) as err:
            last = repr(err)
        time.sleep(every)
    sys.exit(f"FAIL {what}: {last}")


def expect(what, cond, detail=""):
    if not cond:
        sys.exit(f"FAIL {what} {detail}")
    print(f"ok   {what} {detail}")


def wait():
    eventually("grafana health", lambda: (call("GET", "/api/health", auth=False)[1].get("database") == "ok", "database ok"))


def token(path):
    st, sa = call("POST", "/api/serviceaccounts", {"name": "slack-relay", "role": "Viewer"})
    expect("service account", st in (200, 201), f"HTTP {st}")
    st, tok = call("POST", f"/api/serviceaccounts/{sa['id']}/tokens", {"name": "slack-relay"})
    expect("service account token", st == 200 and tok["key"].startswith("glsa_"), f"HTTP {st}")
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    os.write(fd, tok["key"].encode())
    os.close(fd)


def expected_rules(directory):
    count = 0
    for f in pathlib.Path(directory).glob("rules-*.json"):
        count += sum(len(g["rules"]) for g in json.loads(f.read_text(encoding="utf-8"))["groups"])
    return count


def receiver_test(channel, key):
    name = base64.urlsafe_b64encode(b"slack-default").decode().rstrip("=")
    settings = {
        "url": RELAY + channel,
        "httpMethod": "POST",
        "title": '{{ template "starter.slack.title" . }}',
        "message": '{{ template "starter.slack.text" . }}',
        "maxAlerts": 50,
        "hmacConfig": {"secret": key, "header": "X-Grafana-Alerting-Signature", "timestampHeader": "X-Grafana-Alerting-Timestamp"},
    }
    path = f"/apis/notifications.alerting.grafana.app/v1beta1/namespaces/default/receivers/{name}/test"
    st, res = call("POST", path, {"integration": {"type": "webhook", "version": "v1", "settings": settings}})
    expect("receiver test api", st == 200, str(st))
    return res.get("error", "")


def snapshot_panel():
    st, dash = call("GET", "/api/dashboards/uid/alert-snapshots")
    expect("snapshot dashboard", st == 200)
    panels = {p["title"]: p["id"] for p in dash["dashboard"]["panels"]}
    return panels["NodeMemoryHigh"]


def firing_rule(folder_uid, panel_id):
    return {
        "uid": "e2e-always-firing",
        "title": "E2EAlwaysFiring",
        "folderUID": folder_uid,
        "ruleGroup": "e2e",
        "condition": "B",
        "for": "0s",
        "noDataState": "OK",
        "execErrState": "Error",
        "labels": {"severity": "warning"},
        "annotations": {"summary": "e2e test", "__dashboardUid__": "alert-snapshots", "__panelId__": str(panel_id)},
        "data": [
            {"refId": "A", "datasourceUid": "prometheus", "relativeTimeRange": {"from": 600, "to": 0},
             "model": {"refId": "A", "expr": "vector(1)", "instant": True}},
            {"refId": "B", "datasourceUid": "__expr__", "relativeTimeRange": {"from": 600, "to": 0},
             "model": {"refId": "B", "type": "threshold", "expression": "A",
                       "conditions": [{"evaluator": {"type": "gt", "params": [0]}}]}},
        ],
    }


def verify(directory):
    _, health = call("GET", "/api/health", auth=False)
    expect("grafana database", health.get("database") == "ok", health.get("version", ""))
    _, ds = call("GET", "/api/datasources")
    expect("prometheus datasource from kube-prometheus-stack", any(d["uid"] == "prometheus" and d["isDefault"] for d in ds))
    eventually("kubernetes dashboards", lambda: (len(call("GET", "/api/search?type=dash-db&limit=500")[1]) >= 20, "loaded"))
    want = expected_rules(directory)
    eventually("provisioned alert rules", lambda: (len(call("GET", "/api/v1/provisioning/alert-rules")[1]) == want, f"{want} rules"))
    _, receivers = call("GET", "/apis/notifications.alerting.grafana.app/v1beta1/namespaces/default/receivers")
    signed = [i["spec"]["title"] for i in receivers["items"]
              if any("hmacConfig.secret" in x.get("secureFields", {}) for x in i["spec"]["integrations"])]
    expect("contact points carry the HMAC secret", sorted(signed) == ["slack-default", "slack-events", "slack-oncall"], str(signed))
    _, policy = call("GET", "/api/v1/provisioning/policies")
    expect("notification policy", policy["receiver"] == "slack-default")

    def members():
        _, metrics = call("GET", "/metrics", auth=False)
        line = [l for l in metrics.splitlines() if l.startswith("grafana_alertmanager_cluster_members ")]
        return (bool(line) and line[0].split()[1] == "2", line[0] if line else "missing")
    eventually("grafana alerting cluster (HA through the gossip NetworkPolicy)", members)

    key = secret("HMAC_FILE")
    expect("signed webhook accepted, wrong channel", "404" in receiver_test("nope", key))
    expect("unsigned/wrong key rejected", "401" in receiver_test("nope", "wrong-key-" + "x" * 30))
    expect("real payload parsed and posted (fake Slack token -> 502)", "502" in receiver_test("default", key))

    st, folders = call("GET", "/api/folders")
    folder = next(f["uid"] for f in folders if f["title"] == "Platform Alerts")
    st, res = call("POST", "/api/v1/provisioning/alert-rules", firing_rule(folder, snapshot_panel()))
    expect("temporary always-firing rule", st in (200, 201), str(st))
    print("     the relay log is checked by run.sh for the rendered graph")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    cmd = sys.argv[1]
    if cmd == "wait":
        wait()
    elif cmd == "token" and len(sys.argv) == 3:
        token(sys.argv[2])
    elif cmd == "verify" and len(sys.argv) == 3:
        verify(sys.argv[2])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
