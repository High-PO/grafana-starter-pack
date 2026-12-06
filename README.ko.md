# grafana-starter-pack

[English](README.md) | **한국어**

회사에서 Grafana를 쿠버네티스에 올릴 때 바로 시작할 수 있는 스타터팩입니다. 이 팩이 맞춰 주는 것은 다음과 같습니다.

- 이중화
- SSO 로그인
- 비밀값은 Git 밖에 보관
- 알림 룰은 전부 코드로 관리
- Slack 알림에 문제 그래프 사진까지 붙여서 전송

구성은 네 가지입니다.

- **설치 방식(프로필) 3가지**
  - A: kube-prometheus-stack에 들어 있는 Grafana를 그대로 쓰기
  - B: kube-prometheus-stack에서 Grafana를 끄고 Grafana를 따로 설치하기
  - C: Grafana만 설치하고 이미 있는 Mimir / Thanos / Prometheus를 붙이기
- **기업용 Grafana 기본 설정**: 세 프로필이 똑같이 씁니다.
  - 2대 운영, PostgreSQL 공용 DB
  - 알림 클러스터링
  - OIDC SSO와 그룹 → 권한 매핑
  - 보안 헤더, TLS Ingress, NetworkPolicy
  - 이미지 렌더러, 사이드카 프로비저닝
- **알림을 코드로**: 노드·워크로드·모니터링 룰, 라우팅, 메시지 템플릿을 Rust로 선언합니다. 생성할 때 검사를 거쳐 Grafana 프로비저닝 파일로 씁니다.
- **Slack 중계 서비스**: Grafana 기본 Slack 연동은 그래프를 쓰레드 댓글로 따로 올립니다. 이 서비스(Rust)는 알림 하나를 Grafana 모양의 메시지 하나로 보내고, 그래프를 색 상자 안에 넣습니다. webhook은 Grafana가 HMAC으로 서명하고, 중계 서비스는 서명을 확인한 뒤에야 본문을 읽습니다([docs/security.md](docs/security.md)).

```
                ┌──────────────── profiles/ (공식 차트에 넣는 values) ────────────────┐
                │  A: kube-prometheus-stack + 내장 Grafana                             │
                │  B: kube-prometheus-stack (grafana.enabled=false) + grafana 차트     │
                │  C: grafana 차트 + 외부 Mimir / Thanos / Prometheus                  │
                └──────────────────────────────────────────────────────────────────────┘
                                                  │
 crates/alerting (Rust) ─cargo run─▶ chart/ (애드온 차트, Grafana와 같은 네임스페이스)
                                             ├─ ConfigMap grafana_alert="1"     → 룰, contact point, 정책, 템플릿
                                             ├─ ConfigMap grafana_dashboard="1" → "Alert Snapshots" 대시보드
                                             └─ slack-relay (Rust) ── 패널 렌더 ── Slack 전송
```

## 어떤 프로필을 고를까

| | A. KPS 내장 | B. KPS + 별도 Grafana | C. Grafana 단독 |
|---|---|---|---|
| 이럴 때 | 아무것도 없고 클러스터 하나 | KPS는 쓰지만 Grafana는 따로 업그레이드하고 싶다 | 메트릭 저장소(Mimir, Thanos, AMP 등)가 이미 있다 |
| 차트 | kube-prometheus-stack | kube-prometheus-stack + grafana | grafana |
| 대시보드 / 데이터소스 | KPS가 제공 | KPS가 제공 (`forceDeploy*`) | 직접 준비 |

자세한 차이와 주의점은 [docs/profiles.md](docs/profiles.md)에 있습니다.

## 설치 순서 (프로필 B 기준)

```bash
kubectl create namespace monitoring
```

1. Secret `grafana-admin`, `grafana-env`를 만들고([examples/secrets.example.yaml](examples/secrets.example.yaml)) PostgreSQL DB를 준비합니다.
2. `profiles/b-kps-separate-grafana/`의 `example.com`, `example.internal` 자리 값을 우리 환경 값으로 바꿉니다.
3. 차트 설치:

```bash
helm upgrade --install kps oci://ghcr.io/prometheus-community/charts/kube-prometheus-stack \
  --version 94.5.0 -n monitoring -f profiles/b-kps-separate-grafana/values-kube-prometheus-stack.yaml
helm upgrade --install grafana oci://ghcr.io/grafana-community/helm-charts/grafana \
  --version 14.7.1 -n monitoring -f profiles/b-kps-separate-grafana/values-grafana.yaml
```

4. Slack 앱, Grafana Viewer 서비스 계정 토큰, Secret `grafana-slack-relay`를 만듭니다([docs/slack-relay.md](docs/slack-relay.md)). HMAC 키(`openssl rand -hex 32`) 하나를 만들어 `grafana-env`에는 `SLACK_RELAY_HMAC_SECRET`로, 중계 Secret에는 `hmac-secret`으로 같은 값을 넣습니다.
5. 애드온 차트 설치:

```bash
helm upgrade --install starter ./chart -n monitoring \
  -f profiles/b-kps-separate-grafana/values-starter-pack.yaml
```

## 호환성

| | |
|---|---|
| Kubernetes | 1.25 이상 (CI에서 1.34·1.37로 실제 설치 검증) |
| cgroup | v2, v1 모두 지원. v1 노드는 Kubernetes 1.34 이하이거나 kubelet `failCgroupV1: false`가 필요합니다. 1.35부터 kubelet 자체가 v1 노드에서 기본으로 기동을 거부하기 때문이고, 스타터팩 구성 요소는 cgroup을 읽지 않습니다 |
| CPU | amd64, arm64 |
| Grafana | 13.x (webhook 서명은 12 이상 필요) |

자세한 내용은 [docs/compatibility.md](docs/compatibility.md)에 있습니다.

## 폴더 구성

| 경로 | 내용 |
|---|---|
| [`profiles/`](profiles) | kube-prometheus-stack 94.5.0, grafana 14.7.1용 values. 프로필마다 폴더 하나 |
| [`chart/`](chart) | 애드온 차트: 알림 ConfigMap, 스냅샷 대시보드, Slack 중계, HA gossip NetworkPolicy |
| [`crates/alerting/`](crates/alerting) | 룰·contact point·정책·템플릿 생성기 (Rust) |
| [`crates/slack-relay/`](crates/slack-relay) | Slack 중계 서비스 (Rust, HTTP/1.1, 포스트 양자 키 교환 rustls, 7MB distroless 이미지) |
| [`examples/secrets.example.yaml`](examples/secrets.example.yaml) | 필요한 Secret과 키 전체 (자리 표시 값) |
| [`docs/`](docs) | [프로필](docs/profiles.md) · [기업용 설정](docs/enterprise.md) · [알림 코드](docs/alerting.md) · [Slack 중계](docs/slack-relay.md) · [보안 설계](docs/security.md) · [호환성](docs/compatibility.md) |

## 기업용 설정 요약

| 영역 | 설정 | 이유 |
|---|---|---|
| 이중화 | `replicas: 2`, PDB, anti-affinity | 노드를 비우거나 노드가 죽어도 유지 |
| 상태 저장 | PostgreSQL, PVC 없음 | SQLite는 여러 대가 같이 못 씀 |
| 알림 이중화 | `headlessService`, `unified_alerting.ha_peers` | 여러 대가 한 클러스터로 묶여 알림을 한 번만 보냄 |
| 비밀값 | `admin.existingSecret`, `envFromSecrets` | values나 ConfigMap에 비밀번호가 남지 않음 |
| 암호화 키 | `GF_SECURITY_SECRET_KEY` | 모든 replica가 같은 키를 써야 DB 안의 데이터소스 비밀번호를 읽음 |
| 로그인 | OIDC SSO, 그룹 → Admin/Editor/Viewer, 가입·익명 접근 차단 | 계정을 회사 IdP에서 관리 |
| 브라우저 보안 | `cookie_secure`, HSTS, CSP | HTTPS 전용 쿠키와 보안 헤더 |
| 네트워크 | TLS Ingress(또는 Gateway API), NetworkPolicy | 필요한 포트만 열기 |
| 운영 | 차트·이미지 버전 고정, JSON 로그, ServiceMonitor | 재현 가능한 배포와 Grafana 자체 모니터링 |

설정마다 무엇을 바꿔야 하는지는 [docs/enterprise.md](docs/enterprise.md)에 있습니다.

## 꼭 알아둘 함정

**설정·배포 관련**
- **비밀값을 `grafana.ini`에 쓰면 렌더 실패:** 차트의 `assertNoLeakedSecrets`가 막습니다. 비밀값은 `GF_*` 환경변수(Secret)나 `$__env{}` / `$__file{}`로 넣습니다.
- **네트워크 정책이 gossip을 막음:** Grafana 차트의 NetworkPolicy는 HTTP 포트만 엽니다. 여러 대로 돌리면 알림 gossip 포트(9094)가 막혀서 알림이 replica 수만큼 중복으로 갑니다. 애드온 차트의 `grafanaHA.gossipNetworkPolicy.enabled`를 켜세요(프로필에는 켜져 있음).

**kube-prometheus-stack 관련**
- **팀 모니터가 무시됨:** 기본값은 `release: <릴리스명>` 라벨이 붙은 ServiceMonitor/PrometheusRule만 수집합니다. 그래서 프로필에서 `*SelectorNilUsesHelmValues: false`로 바꿨습니다.
- **`defaultRules.create: false` 금지:** 대시보드가 쓰는 recording 룰까지 사라집니다. 프로필은 알림 그룹만 끄고 recording 그룹은 남깁니다.
- **Alertmanager를 끌 때 데이터소스도 끄기:** `alertmanager.enabled: false`만으로는 Grafana의 Alertmanager 데이터소스가 남아서 깨진 데이터소스가 됩니다. `grafana.sidecar.datasources.alertmanager.enabled: false`도 같이 꺼야 합니다.
- **CRD는 업그레이드되지 않음:** `helm upgrade`로는 CRD가 안 올라갑니다. `crds.upgradeJob`을 켜거나 CRD를 먼저 적용하세요.
- **관리형 클러스터 수집 실패:** EKS / GKE / AKS는 etcd, scheduler, controller-manager를 수집할 수 없으니 끄세요.

**알림 코드 관련**
- **HMAC 키는 양쪽이 같아야 함:** Grafana의 `SLACK_RELAY_HMAC_SECRET`와 중계 Secret의 `hmac-secret`이 다르면 모든 알림이 401(`signature_mismatch`)로 거절됩니다.
- **Grafana 업그레이드 후 400이 나면:** 중계 서비스는 모르는 webhook 필드를 기본으로 거절합니다(`payload_unknown_field`). 중계 서비스를 업데이트하거나 `RELAY_UNKNOWN_FIELDS=ignore`로 바꾸세요.
- **알림 파일의 `$`는 치환됨:** 알림 프로비저닝 파일의 `$이름`은 Grafana가 환경변수로 바꿉니다. `{{ $labels.x }}`가 깨지므로 `{{ .Labels.x }}`를 씁니다(테스트가 잡아 줌).

## 개발

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cd crates/alerting && cargo run -p starter-alerting     # 룰을 바꾸면 chart/files 를 다시 생성
cargo deny check all                                     # 취약점·라이선스·출처·금지 크레이트 검사
helm lint chart --set grafana.url=http://grafana.monitoring
```

CI는 다음을 검사합니다.
- 포맷, 엄격 린트(경고도 실패), 테스트
- 생성 파일이 최신인지
- 모든 PromQL을 Prometheus 공식 `promtool`로 파싱
- `cargo deny`: RUSTSEC 취약점, 유지보수 중단·unsound·yanked 크레이트, 라이선스, 출처
- 모든 프로필이 고정 버전 공식 차트로 렌더되는지

`slack-relay-v<버전>` 태그를 푸시하면 중계 서비스 이미지(amd64, arm64)를 SBOM·출처 증명과 함께 GHCR에 올립니다.

## 함께 보기

- [homelab-watcher](https://github.com/High-PO/homelab-watcher): 같은 홈랩의 실제 메트릭으로 움직이는 3D "집" Grafana 패널

## 라이선스

[MIT](LICENSE)
