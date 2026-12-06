#!/usr/bin/env bash
# End-to-end test: profile B (kube-prometheus-stack + separate Grafana) and the starter pack on
# a kind cluster, with a locally built relay image and a fake Slack token.
#
#   ci/e2e/run.sh <relay-image>       # the image must already be loaded into the cluster
#
# Proves, against real Grafana: provisioning, HA clustering through NetworkPolicies, HMAC-signed
# webhooks (accepted / rejected), the strict payload check, panel rendering, and that only
# Grafana can reach the relay. No real Slack message is sent (the token is fake).
set -euo pipefail

IMAGE="${1:?usage: run.sh <relay-image>}"
NS=monitoring
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
WORK="$(mktemp -d)"
# Git Bash on Windows: hand Windows tools (kubectl.exe, helm.exe, python.exe) C:/... paths.
if command -v cygpath >/dev/null 2>&1; then
  HERE="$(cygpath -m "$HERE")"; ROOT="$(cygpath -m "$ROOT")"; WORK="$(cygpath -m "$WORK")"
fi
PF_PID=""
cleanup() {
  [ -n "$PF_PID" ] && kill "$PF_PID" 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT
umask 077

PYTHON="${PYTHON:-python3}"
KPS_VERSION=94.5.0
GRAFANA_VERSION=14.7.1
CURL_IMAGE=curlimages/curl:8.11.1

# helm with retries: a busy API server (image pulls on a slow disk) can time out authorization
# and answer "forbidden" once; the second attempt succeeds.
helm_install() {
  for attempt in 1 2 3; do
    if helm upgrade --install "$@"; then return 0; fi
    echo "helm attempt $attempt failed, retrying in 20s"; sleep 20
  done
  return 1
}

echo "== environment"
echo "cgroup: $(stat -fc %T /sys/fs/cgroup 2>/dev/null || echo unknown) (cgroup2fs = v2, tmpfs = v1)"
kubectl version | grep -i server

echo "== secrets (random, never printed)"
# No trailing newline: Grafana uses environment values verbatim, so "key\n" would be a different
# HMAC key (and admin password) than "key".
for name in db seckey oauth hmac admin; do openssl rand -hex 32 | tr -d '\r\n' > "$WORK/$name"; done
printf 'xoxb-e2e-0000000000-fake-token' > "$WORK/slack"
kubectl create namespace "$NS"
kubectl -n "$NS" create secret generic postgres --from-file=password="$WORK/db"
kubectl -n "$NS" create secret generic grafana-admin --from-literal=admin-user=admin --from-file=admin-password="$WORK/admin"
kubectl -n "$NS" create secret generic grafana-env \
  --from-file=GF_DATABASE_PASSWORD="$WORK/db" \
  --from-file=GF_SECURITY_SECRET_KEY="$WORK/seckey" \
  --from-file=GF_AUTH_GENERIC_OAUTH_CLIENT_SECRET="$WORK/oauth" \
  --from-file=SLACK_RELAY_HMAC_SECRET="$WORK/hmac"

echo "== postgres"
kubectl apply -f "$HERE/postgres.yaml"
kubectl -n "$NS" rollout status deploy/postgres --timeout=5m

echo "== profile B: kube-prometheus-stack + Grafana"
helm_install kps oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack --version "$KPS_VERSION" -n "$NS" \
  -f "$ROOT/profiles/b-kps-separate-grafana/values-kube-prometheus-stack.yaml" -f "$HERE/values-kps.yaml" \
  --wait --timeout 15m
helm_install grafana oci://ghcr.io/grafana-community/helm-charts/grafana --version "$GRAFANA_VERSION" -n "$NS" \
  -f "$ROOT/profiles/b-kps-separate-grafana/values-grafana.yaml" -f "$HERE/values-grafana.yaml" \
  --wait --timeout 15m

kubectl -n "$NS" port-forward --address 127.0.0.1 svc/grafana 13000:80 >/dev/null 2>&1 &
PF_PID=$!
export ADMIN_PASSWORD_FILE="$WORK/admin" HMAC_FILE="$WORK/hmac"
"$PYTHON" "$HERE/check.py" wait
"$PYTHON" "$HERE/check.py" token "$WORK/grafana-token"

echo "== starter pack"
kubectl -n "$NS" create secret generic grafana-slack-relay \
  --from-file=slack-bot-token="$WORK/slack" \
  --from-file=grafana-token="$WORK/grafana-token" \
  --from-file=hmac-secret="$WORK/hmac" \
  --from-literal=image-channel=C0000000003 \
  --from-literal=channel-default=C0000000001 \
  --from-literal=channel-oncall=C0000000002
helm_install starter "$ROOT/chart" -n "$NS" \
  -f "$ROOT/profiles/b-kps-separate-grafana/values-starter-pack.yaml" \
  --set slackRelay.image.repository="${IMAGE%:*}" --set slackRelay.image.tag="${IMAGE##*:}" \
  --set slackRelay.image.pullPolicy=Never \
  --wait --timeout 5m

echo "== checks"
"$PYTHON" "$HERE/check.py" verify "$ROOT/chart/files/alerting"

relay_log() { kubectl -n "$NS" logs deploy/starter-slack-relay; }
wait_for_log() {
  local what="$1" pattern="$2"
  for _ in $(seq 1 60); do
    if relay_log | grep -q "$pattern"; then echo "ok   $what"; return 0; fi
    sleep 5
  done
  echo "FAIL $what"; relay_log | tail -20; return 1
}
wait_for_log "relay verified a real Grafana signature (unknown channel after auth)" '"reason":"unknown_channel"'
wait_for_log "relay rejected a wrong signature" '"reason":"signature_mismatch"'
wait_for_log "real Grafana payload passed the strict field check and reached Slack" '"reason":"invalid_auth"'
# The always-firing rule carries a panel: the relay renders it (PNG of the exact size) and only
# then fails at the Slack upload with the fake token.
wait_for_log "panel rendered through Grafana's image renderer" '"msg":"graph_skipped".*"reason":"invalid_auth"'
if relay_log | grep -qE '"reason":"(payload_|grafana_render)'; then
  echo "FAIL relay rejected a Grafana payload or could not render"; relay_log | tail -20; exit 1
fi

echo "== NetworkPolicy: only Grafana may call the relay"
probe() {
  # Prints the HTTP status, or 000 when the connection is refused / times out.
  kubectl -n "$NS" run "np-probe-$1" --rm -i --restart=Never --image="$CURL_IMAGE" --command -- \
    sh -c "echo RESULT=\$(curl -s -m 5 -o /dev/null -w '%{http_code}' $2)" 2>/dev/null | grep -oE 'RESULT=[0-9]{3}' | head -1
}
# Control: the probe pod itself works (Grafana's own policy admits any source on its HTTP port).
[ "$(probe control http://grafana/api/health)" = "RESULT=200" ] || { echo "FAIL probe pod cannot reach Grafana"; exit 1; }
[ "$(probe relay http://starter-slack-relay:8080/healthz)" = "RESULT=000" ] || { echo "FAIL a non-Grafana pod reached the relay"; exit 1; }
echo "ok   non-Grafana pod blocked, Grafana reachable"

echo "== all e2e checks passed"
