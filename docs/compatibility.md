# Compatibility

## What is supported

| | Supported | Verified by |
|---|---|---|
| Kubernetes | 1.25 and newer (`kubeVersion: ">=1.25.0-0"`) | CI e2e on 1.34 and 1.37 (kind) |
| cgroup v2 | yes | CI e2e (GitHub runners use cgroup v2) |
| cgroup v1 | yes, on Kubernetes ≤ 1.34, or newer with kubelet `failCgroupV1: false` | local kind run on a cgroup v1 Docker host (1.34) |
| CPU architecture | amd64, arm64 (multi-arch relay image) | image build for both, both images started |
| Grafana | 13.x (grafana-community chart 14.7.1); webhook `hmacConfig` needs Grafana 12 or newer | CI e2e |
| kube-prometheus-stack | 94.5.0 | CI render + e2e |
| Image renderer | v5.12.12 | CI e2e (rendered panel through the relay) |
| NetworkPolicies | any CNI that enforces them (Calico, Cilium, ...) | CI e2e with Calico |

## cgroup v1 and v2

None of the starter-pack components read cgroups:

- the relay is a static binary that sizes nothing from cgroup limits;
- the generator runs at build time;
- the chart only sets standard `resources`.

They behave the same on cgroup v1 and v2. What depends on the cgroup version is **Kubernetes
itself**. Since Kubernetes 1.35 the kubelet refuses to start on a cgroup v1 host unless the
kubelet configuration sets `failCgroupV1: false`, and cgroup v1 support is planned for removal
upstream. If your nodes still run cgroup v1 (older distributions, some WSL2 / Docker Desktop
setups), use Kubernetes 1.34 or set that flag, and plan the move to cgroup v2.

For a local test on a cgroup v1 Docker host, create the kind cluster with a 1.34 node image:

```bash
kind create cluster --image kindest/node:v1.34.11
```

## NetworkPolicies

The chart ships two policies: only Grafana may call the relay, and Grafana replicas may gossip on
9094. They only take effect if the cluster's CNI enforces NetworkPolicies. Some setups do not
(for example kind's default CNI on certain hosts), so test with a probe pod:

```bash
kubectl -n monitoring run probe --rm -i --restart=Never --image=curlimages/curl -- \
  curl -s -m 5 -o /dev/null -w '%{http_code}\n' http://starter-slack-relay:8080/healthz
# 000 = blocked (enforced), 200 = reachable (not enforced)
```

The relay does not depend on the policy for its security: every webhook must carry a valid HMAC
signature (see [security.md](security.md)).

## Image renderer size

Grafana image renderer v5 never renders smaller than 1000×500 pixels: smaller requests come back
at that size. The relay therefore defaults to 1000×500 and accepts any PNG that is at least the
requested size and at most 8192×8192.

## End-to-end test

`ci/e2e/run.sh` installs profile B and the starter pack on a kind cluster and checks, against real
Grafana:

- provisioning
- HA clustering through the NetworkPolicies
- HMAC-signed webhooks: accepted, and rejected with a wrong key
- the strict payload check with Grafana's real payload
- panel rendering
- that only Grafana can reach the relay

It runs in CI for Kubernetes 1.34 and 1.37. To run it locally on a cluster with an enforcing CNI:

```bash
docker build -f crates/slack-relay/Dockerfile -t slack-relay:e2e .
kind load docker-image slack-relay:e2e --name <cluster>
ci/e2e/run.sh slack-relay:e2e
```
