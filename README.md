# Liar Minesweeper · search-mine

> **다인전:** [공개·초대 방과 2~4인 레이스](docs/design/20-multiplayer-rooms.md)의 구현과 [4인 통합 검증](docs/verification/249-multiplayer-integration.md)을 마쳤습니다. 첫 완주 즉시 종료, 나머지 참가자의 열린 안전칸 수 순위, 무작위 상대 공격과 같은 방 재대결을 지원합니다.

**내 정보:** `/{locale}/me`에서 최근90일 전적을 확인하고, `/me/history`·`/me/account`·`/me/privacy`에서 기록·계정·현재 동의를 관리합니다. [조회 API 검증 #177](docs/verification/177-my-info-read-api.md)과 [화면·파일 제거 검증 #178](docs/verification/178-my-info-pages.md)을 확인하세요. 개인 데이터 파일 다운로드와 구 export/replay API는 제거하며, 이 기기 설정은 로그인 없이 `/settings`에서 사용합니다.

상대 숫자를 속이고, 논리로 간파해 반격하는 웹 1:1 지뢰찾기 프로젝트입니다. PC·모바일, 최소 정보 OAuth 계정, 봇·친구 대전, 데일리와 8언어 지원을 설계합니다.

**현재 상태:** 코어·웹 shell·OAuth 계정·온라인 대전/재접속·영속 복구·공식 데일리/순위/공유·필수 지표 기반과 내 정보 화면을 구현했습니다. 실제 제공자/CMP 운영 검수·외부 설정과 관찰/출시 조건은 백로그에서 구분합니다. [계정 화면·실제 HTTPS 검증](docs/verification/46-oauth-account-ui.md)을 확인하세요. [거짓말 검증 결과와 제한](docs/verification/06-lie-certification.md)·[규칙](docs/verification/07-rule-engine.md)·[봇 검증](docs/verification/08-public-bots.md)·[WASM 검증](docs/verification/09-public-wasm.md)·[웹 shell](docs/verification/10-atomic-shell.md)·[보드 검증과 화면](docs/verification/11-public-board.md)·[실제 로컬 대전/학습](docs/verification/12-local-practice-tutorial.md)·[데일리/기록/공유](docs/verification/13-utc-daily-records-share.md)·[오프라인/업데이트/대기](docs/verification/14-public-offline-cache.md)을 확인하세요. 제공된 원문은 [docs/planning](docs/planning/HANDOFF_PROMPT.md)에 보존했고 기존 Next/Nest 프로젝트는 확인을 받아 제거했습니다.

운영 중 원본 보존 정리는 [#215 검증](docs/verification/215-source-retention.md)을 따릅니다. 원래7일 seed/리플레이와90일 전적을 bounded 주기로 정리하고, 연결 이벤트 삭제 시 통계 수집 범위를 함께 보정합니다. 실제 백업 복구·별도 매체 검수는 #25에 남습니다.

원래 만료일별 권리 원장의 암호화 checkpoint와 전체 인증 후 복구는 [운영자 원장 절차](docs/workflow/encrypted-rights-ledger.md)를 따릅니다.

복구 대상의 기본 차단과 owner 전용 삭제 원장 적용은 [복구 격리 절차](docs/workflow/recovery-quarantine.md)를 따릅니다. 빈 설치만 최초 활성화하고 복구/기존 DB는 자동 재개하지 않습니다.

## 실행 환경별 빠른 시작

**운영체제별 시작 파일**은 [테스트망](tests/launch/README.md)과 [배포망](deploy/launch/README.md)에 있습니다. 각 폴더에서 Mac은 `start.command`, Linux는 `start.sh`, Windows는 `start.cmd`를 실행하세요. 인수 없이 열면 서비스를 선택할 수 있습니다. Python 3.10 이상과 Docker Compose가 필요합니다. 테스트망은 [개발 환경](#개발-실행)도 준비하세요.

| 환경 | Mac | Linux | Windows PowerShell |
|---|---|---|---|
| 게임 시험 | `./tests/launch/start.command game` | `./tests/launch/start.sh game` | `.\tests\launch\start.cmd game` |
| 운영자 시험 | `./tests/launch/start.command admin` | `./tests/launch/start.sh admin` | `.\tests\launch\start.cmd admin` |
| 배포 상태 확인 | `./deploy/launch/start.command game status` | `./deploy/launch/start.sh game status` | `.\deploy\launch\start.cmd game status` |

기본 게임 시험은 `https://localhost:8443/ko/`에서 모의 로그인과 일반 16×16 대전을 제공합니다. 포트가 사용 중이면 `game --port 8445`로 시작하세요. LAN 접속에는 [사설 IP와 HTTPS 인증서](tests/launch/README.md)가 필요합니다. 운영자 시험은 `https://localhost:8444/`에서 독립 시험 데이터로 동작합니다.

이 저장소는 게임 웹/API와 운영자 웹/API를 분리합니다. 모든 명령은 저장소 루트에서 실행합니다. 로컬 개발의 도구 설치는 [개발 실행](#개발-실행)을 먼저 따릅니다. 운영 호스트에서는 실제 URL, secret 파일, 검토한 이미지 및 외부 계정 설정을 준비합니다.

| 환경 | 접속 | 실행 절차 |
|---|---|---|
| 개발 PC | `http://127.0.0.1:5173/ko/` | [로컬 연습 및 API](#개발-실행) |
| 테스트망(LAN) | `http://<내부 IP>:5173/ko/` 또는 준비된 사설 HTTPS | [같은 네트워크에서 플레이](#테스트망-lan-실행) |
| 인증·온라인 통합 시험 | `https://localhost:8443/` (fixture) | [실DB·HTTPS 테스트](#테스트망-자동-검증) |
| 운영자 콘솔 통합 시험 | `https://localhost:8444/` (fixture) | [실DB·운영자 가상 인증 시험](#테스트망-자동-검증) |
| 공개 운영 게임 | 실제 HTTPS 게임 도메인 | [Cloudflare Tunnel 배포](#운영망-게임-배포) |
| 운영자 콘솔 | `https://liar-admin.<tailnet>.ts.net/` | [Tailscale 사설망 배포](#운영망-운영자-콘솔-배포) |

게임의 공개 경로는 Cloudflare → cloudflared(Edge망) → Nginx → Rust 게임 서버 → PostgreSQL입니다. 운영자는 Tailscale Serve → 운영자 웹 → 운영자 API를 사용하고, `admin_db` 망의 제한된 DB 역할과 `ops` 망의 인증된 내부 listener로 필요한 정보에 접근합니다. 운영 Compose는 호스트 공개 포트 없이 구성합니다. [네트워크 설계](docs/design/22-operator-service.md) · [운영자 상세 설계](docs/design/23-operator-console.md).

### 테스트망 LAN 실행

**방화벽 설정**은 다른 기기에서 접속할 때만 필요할 수 있습니다. 같은 컴퓨터에서 `localhost`로 시험하면 수신 규칙을 추가할 필요가 없습니다. 같은 Wi-Fi에서는 게임을 실행하는 컴퓨터에서만 아래 표의 웹 포트를 허용하세요.

| 시험 | 허용할 TCP 포트 |
|---|---|
| 로그인 없는 HTTP 연습 | 5173 |
| HTTPS 다인전 | 기본 8443 또는 `--port`로 지정한 하나의 포트. 이 Mac에서는 8445 |
| 운영자 시험, API, DB | 추가 허용 없음. 8444·3001·3003·54329·54330은 로컬 전용 |

[Mac·Linux·Windows 방화벽 허용, 확인 및 해제](tests/launch/README.md#lan-방화벽-설정)에서 운영체제별 절차를 확인하세요. 공유기 포트포워딩은 필요 없습니다.

**무계정 웹 플레이:** 개발 환경을 준비하고 최신 소스에서 아래를 실행합니다. `192.168.0.10`은 테스트 호스트의 실제 내부망 IP로 바꿉니다. 같은 LAN의 기기에서 `http://192.168.0.10:5173/ko/`로 접속합니다.

```sh
yarn install --immutable
yarn wasm:build
yarn workspace @liar/web vite --host 192.168.0.10 --port 5173 --strictPort
# 종료: Ctrl+C
```

HTTP LAN 접속은 로컬 봇·튜토리얼·데일리 연습을 확인할 때 사용합니다. 인증·온라인 매치/PWA까지 사람과 시험하려면 신뢰되는 HTTPS 진입점에서 웹 정적 파일·`/api/`·WS를 동일 origin으로 연결합니다. DB/API는 호스트 loopback에 두고 테스트 참가자에게 HTTPS 웹 진입점만 허용합니다. [내부망과 OAuth 경계](#내부망-테스트와-도메인-없는-oauth의-구분)에서 인증서/redirect 조건을 확인할 수 있습니다.

**다인전 LAN 플레이테스트:** [테스트망 실행 파일](tests/launch/README.md)의 `game --host … --name … --cert … --key …`를 사용하세요. 이 방법은 새 clone에서도 사용할 수 있습니다. 기존 Mac의 Git 제외 `.tmp/lan-playtest/`가 준비돼 있다면 아래 방법도 사용할 수 있습니다. 두 도구는 같은 포트를 사용하므로 하나씩 실행하세요.

```sh
bash .tmp/lan-playtest/start.sh
# 다른 터미널에서 종료
bash .tmp/lan-playtest/stop.sh
```

기존 로컬 도구의 웹은 HTTPS `8443`, API `127.0.0.1:3001`, 시험 PostgreSQL `127.0.0.1:54330`입니다. 현재 접속 hostname·IP와 공개 CA 신뢰 방법은 `.tmp/lan-playtest/README.md`에 기록하고 테스트 기기에서 확인합니다. 테스트 DB/인증 키는 운영 DB 및 계정과 분리합니다. 외부 장비에는 공개 CA 인증서만 전달합니다. `.tmp`의 테스트 빌드·키는 운영 배포에 포함하지 않습니다.

### 테스트망 자동 검증

최신 develop의 제품 게임/운영자 화면을 실제 PostgreSQL과 HTTPS에서 재현합니다. 브라우저 시험의 OAuth 및 패스키가 가상 fixture를 사용하는 점을 구분합니다. 운영 DB 주소나 운영 계정 비밀을 이 셸에 설정하지 않습니다. 아래 macOS/Linux 명령은 [개발 실행](#개발-실행) 준비 뒤 수행합니다. Windows는 기존 [PostgreSQL 시작과 환경변수](#postgresql-시작과-환경변수) 및 [계정 화면 검증](#계정-화면-검증)의 PowerShell 명령을 따릅니다.

```sh
docker compose -f tests/compose.postgres.yml up -d --wait
# 새 시험 DB를 생성해 이전 시험의 계정·시각 기록과 격리합니다.
test_db="liar_e2e_$(date +%Y%m%d%H%M%S)"
docker compose -f tests/compose.postgres.yml exec -T postgres createdb -U liar_test "$test_db"
export DATABASE_URL="postgres://liar_test:development-only@127.0.0.1:54329/$test_db"
export MIGRATION_DATABASE_URL="$DATABASE_URL"
cargo run --locked -p liar-server --bin migrate
unset MIGRATION_DATABASE_URL
yarn playwright install chromium
yarn build
yarn playwright test --project auth
yarn build:admin
yarn test:e2e:admin
docker compose -f tests/compose.postgres.yml stop
unset DATABASE_URL
```

시험 DB는 진단을 위해 보존하며 `stop`은 컨테이너만 정지합니다. 인증 fixture는 3001/3002/8443 및 Vite 5173/4173, 운영자 fixture는 3003/8444의 loopback 포트를 사용하므로 동시에 다른 worktree나 LAN 플레이테스트에서 쓰고 있는 포트와 충돌하지 않게 조정합니다.

운영자 콘솔을 수동으로 시험할 때는 시험 DB 환경이 설정된 터미널에서 `yarn build:admin` 후 `node scripts/start-admin-fixture.mjs`를 실행합니다. 다른 터미널에서 `curl -k -X POST https://localhost:8444/__fixture/bootstrap`으로 최초 시험 owner 초대 코드를 생성하고 `https://localhost:8444/`에서 등록합니다. 종료는 실행 터미널의 Ctrl+C, 이어 시험 DB의 `stop`입니다. `-k`는 저장소의 loopback 시험 인증서에 대한 시험 명령에만 사용합니다.

2026-12-23 develop 기준 공개 PC/mobile·오프라인·인증·운영자 E2E 전체 182건 통과 및 성능 측정은 [#294 회귀 검증](docs/verification/294-full-e2e-regression.md)에 기록합니다.

배포 구조 자체를 검사할 때는 `python3 deploy/tests/smoke.py --browser`와 `python3 deploy/tests/admin_smoke.py`를 실행합니다. 두 검사는 독립적인 합성 DB·컨테이너·임시 secret을 생성하고 소유한 시험 프로젝트를 정리합니다. 사용자 지시로 GitHub Actions는 중지되어 있으며 [로컬 검사 절차](docs/workflow/git-workflow.md#github-actions-사용-중지)를 따릅니다.

### 운영망 게임 배포

미니 PC의 Docker/Compose에서 [컨테이너 배포 절차](docs/workflow/container-deployment.md), [출시 체크리스트](docs/workflow/launch-checklist.md)를 따릅니다. 저장소 밖 `/secure/liar/runtime.env`는 [환경변수 예시](deploy/.env.example)에 맞추고, `LIAR_SECRETS_DIR` 아래 DB·OAuth digest/vault·CSRF·공유 `ops_keys`·등록된 Tunnel token 등 실제 파일과 컨테이너 읽기 권한을 준비합니다. 실제 제공자 등록은 [OAuth 설정](docs/workflow/oauth-configuration.md), 공개 문구/CMP/광고는 [자동 광고 설정](docs/workflow/auto-ads-configuration.md)에 따릅니다. 준비 전에는 기본 광고·제재 명령 차단 상태를 유지합니다.

```sh
# 기본 게임 스택 (프로젝트 이름: liar-sweeper)
game() { docker compose --env-file /secure/liar/runtime.env -f deploy/compose.yml "$@"; }
game config --quiet
# 초기 빌드 및 이미지 검수. 운영 교체 시에는 검토한 불변 이미지 참조를 지정합니다.
game build --pull
game up -d --wait
game ps
```

기본 profile은 외부 Tunnel 연결을 시작하지 않습니다. 운영자가 Cloudflare 대시보드의 도메인·Tunnel 등록 및 token 파일을 구성하고 hostname origin을 `http://web:8080`으로 확인한 후 `game --profile tunnel up -d --wait`를 실행합니다. 실 OAuth를 준비한 경우 [provider override 예시](deploy/providers.example.yml)를 `/secure/liar/providers.yml`에 구성하고 **기동·갱신·종료에서 같은 Compose 파일 조합**을 사용합니다.

```sh
# 실 OAuth까지 설정한 공개 게임 스택 예시
live_game() { docker compose --env-file /secure/liar/runtime.env -f deploy/compose.yml -f /secure/liar/providers.yml --profile tunnel "$@"; }
live_game config --quiet
live_game up -d --wait
live_game ps
# 새 매칭 중단·진행 판 저장 및 정상 종료를 먼저 완료하고 전체 스택 정지
live_game stop server
live_game stop
```

Provider override 없이 Tunnel만 사용한다면 위의 `game --profile tunnel` 명령을 그대로 사용합니다. 실제 정책/광고가 포함된 web 이미지는 [출시 체크리스트의 빌드 명령](docs/workflow/launch-checklist.md#이미지와-공개-문서)으로 검수합니다. 업데이트 전 [백업/복구 및 배포 점검](docs/workflow/release-operations.md), 기존 DB schema와 이미지 호환성·정상 drain을 확인하고 검토한 이미지로 교체합니다. 운영 DB의 볼륨을 제거하지 않습니다. 외부 기기에서는 확정된 HTTPS 도메인으로 게임·WS 연결을 확인하고 Compose에 호스트 공개 `ports`가 없는지 점검합니다.

### 운영망 운영자 콘솔 배포

게임 스택을 먼저 설치합니다. [운영자 콘솔 설치와 운영](docs/workflow/operator-console.md)대로 Tailscale 계정/ACL·기기 승인·MagicDNS/HTTPS 인증서, 패스키를 준비합니다. [운영자 환경 예시](deploy/admin/.env.example)를 `/secure/liar/admin.env`에 맞춰 `LIAR_GAME_PROJECT=liar-sweeper`, 운영자 secret 디렉터리, 게임 공유 secret 경로 및 Tailscale 상태 디렉터리를 설정합니다. 게임에서 만든 `admin_db`, `ops` 망을 사용하므로 게임 Compose 프로젝트 이름과 일치해야 합니다.

```sh
# game stack이 실행된 상태에서 운영자만 별도 기동
admin() { docker compose --env-file /secure/liar/admin.env -f deploy/admin/admin.compose.yml "$@"; }
admin config --quiet
admin build --pull
admin run --rm db-setup
admin --profile tailnet up -d --wait
admin ps
# 최초 관리자 등록(초대 코드는 한 번만 사용, 30분 유효)
admin run --rm bootstrap-owner
# 운영자 콘솔만 종료
admin --profile tailnet stop
```

초대 코드는 실제 사설 `https://liar-admin.<tailnet>.ts.net/`에서 최초 패스키 등록에 사용합니다. Tailnet 외부 기기의 비접속, 공개 포트0, Funnel 비활성, 게임과 운영자 스택의 독립 종료를 확인합니다. 운영자 콘솔 업데이트는 `admin build --pull` 뒤 검토한 이미지로 `admin --profile tailnet up -d --wait`, DB view 변경이 있으면 게임 스택을 먼저 최신화하고 `admin run --rm db-setup`을 다시 실행합니다. 실제 계정·장비 검수와 백업/권리 복구는 기존 운영 절차의 출구로 남아 있습니다. 제재·관리 명령은 승인된 정책과 설정이 갖춰질 때까지 운영 기본 `LIAR_OPS_COMMANDS=disabled`를 유지합니다. 켜는 조건과 순서는 [제재 명령 켜기](docs/workflow/container-deployment.md#제재-명령-켜기)에 있습니다.

## 웹 이용과 앱 설치

전적·계정·설정·공식 순위는 웹에서 조회·처리하며 데일리 PNG 다운로드도 제공하지 않습니다. 결과는 웹 카드에서 확인하고 복사·텍스트 공유할 수 있습니다. `/{locale}/daily/rankings`에서 두 공식 순위를 조회·새로고침합니다.

`/{locale}/settings`에서 선택적으로 Liar Minesweeper를 설치할 수 있습니다. 지원하는 브라우저는 설치 버튼, 그 외에는 브라우저 메뉴·홈 화면 추가 안내를 제공합니다. 설치 없이도 웹 기능을 이용할 수 있습니다. 캐시가 준비된 연습은 오프라인으로, 공식 대전·순위는 연결 후 이용합니다. [설치와 실기기 검수](docs/workflow/pwa-installation.md)·[구현 검증 #221](docs/verification/221-installable-pwa.md)을 확인하세요.

## 먼저 읽을 문서

필수 이벤트의 원본 transaction 수집·원시30일 보존·NSM/D7·익명13개월 보존·내부 운영 조회는 [#145의 #20 통합 감사](docs/verification/145-anonymous-metrics-retention-and-operations.md)까지 완료했다. 실제 사용 지표 달성·선택 수집·운영 장비 실측은 별도다.

[#174 인증 세션별 동의 기반](docs/verification/174-session-consent-authority.md)은 서버 검증 포트·현재 revision/목적별 철회·PostgreSQL 저장 경계다. 현재 동의 view는 #177/#178의 내 정보에서 읽으며, [#182 현재 세션 HTTP](docs/verification/182-consent-control-http.md)는 조회·서버 재검증·목적별/전체 철회를 연결한다. [#184 선택 저장 경계](docs/verification/184-optional-event-storage.md)는 현재 세션/목적/동의 revision을 같은 저장 transaction에서 확인하고 중복·철회 경합·30일 물리 보존을 처리한다. [#188 선택 수집 HTTP](docs/verification/188-optional-event-http.md)는 현재 cookie/CSRF·동의 transaction에 단건 API를 연결한다. [#190 브라우저 연결](docs/verification/190-consent-and-event-client.md)은 내정보의 동의 조회·철회와 현재 목적/서버 동의를 모두 요구하는 선택 전송·landing 수명을 연결한다. 실제 CMP와 운영 수집 검수는 #21의 필수 후속이다. 실제 CMP 없는 재검증은503이며 실행 앱의 선택 분석/광고는 계속 차단한다.

[#134 이벤트 도메인 계약](docs/verification/134-event-domain-contracts.md)은 목적별 동의·재전송 동일성·보존 경계와 bounded NSM/D7 계산을 Rust로 정의한다. [#138 자동 필수 수집](docs/verification/138-atomic-essential-event-producers.md)과 [#140 원시 물리 보존](docs/verification/140-bounded-raw-event-retention.md)을 연결했고 비필수 수집은 #21의 실제 동의 연결 전까지 켜지 않는다.

[#136 필수 이벤트 저장·본인 권리](docs/verification/136-essential-event-store-and-rights.md)는 committed 서버 기록의 최소 PG 저장·보존·삭제를 제공한다. 당시 event 파일 제공은 #178에서 제거했다. 선택 저장 adapter는 #184에서 별도로 구현하며 실행 앱의 선택 수집은 실제 CMP/collector 연결 전까지 차단한다.

- [PRD: 범위와 인수 조건](docs/product/16-PRD.md)
- [설계 검토·승인 항목·요구 추적표](docs/design/00-review-checklist.md)
- [시스템 흐름·시퀀스·ERD](docs/design/21-system-diagrams.md)
- [운영자 전용 서비스·목표 망 분리 설계](docs/design/22-operator-service.md) (후속 구현)
- [운영자 콘솔 상세 설계](docs/design/23-operator-console.md)와 [인증 서버](docs/verification/264-operator-access-server.md)·[로그인/계정/감사 화면](docs/verification/265-operator-access-web.md)·[독립 배포](docs/verification/266-operator-deployment.md) 검증, [설치와 운영 절차](docs/workflow/operator-console.md)
- [초기 대비 설계 변경·현행 계약·남은 출시 출구](docs/design/19-design-evolution.md)
- [전체 문서 안내](docs/README.md)
- [마일스톤·작업 이슈](docs/workflow/backlog.md)
- [Git·PR 규칙](docs/workflow/git-workflow.md)
- [기여와 문서 검사](CONTRIBUTING.md)

## MVP와 기술 선택

4분 동일 판 대전, 노게스 생성과 간파 가능한 숫자 공격, 지목 반사, 10초 봇 백필, 친구 코드, 30초 튜토리얼, UTC 데일리·공유·순위, 캐시된 오프라인 연습을 제공합니다. en/ko/ja/zh-CN/es/pt-BR/de/fr로 시작합니다. 공정성·재미·성능은 아직 실측 전이며 검증되지 않은 약속으로 출시하지 않습니다.

Rust 공유 코어(native/WASM), axum/tokio 서버, TypeScript+Vite+Preact/PixiJS, PostgreSQL/sqlx를 사용합니다. 집 미니 PC Docker Compose를 Cloudflare Tunnel로 공개하고 DB·집 IP·서비스 포트를 외부에 노출하지 않습니다. 자체 사이트 광고만 사용하며 플레이 도중 광고를 표시하지 않습니다.

## 자동 광고

사용자 지시에 따라 [ADR0091](docs/adr/0091-adsense-auto-ads.md)의 AdSense 자동 광고로 전환합니다. 허용 공개 문서/현재 광고 동의에서 교체 가능한 script port를 실행하고 게임 문서를 분리합니다. [#199 연결](docs/verification/199-auto-ads-runtime.md)은 교체 가능한 script와 게임 새문서 경계를 제공합니다. `VITE_CMP_PROVIDER=google`·`VITE_ADSENSE_CLIENT_ID`·공개 정책/CSP 구성과 실제 사이트 승인/운영 설정이 없는 실행 앱은 광고0을 유지합니다. [설정 절차](docs/workflow/auto-ads-configuration.md)를 확인하세요. 과거 [#194 정책 검증](docs/verification/194-ad-request-policy.md)의 자체3판 카운터/H5 전면 계획은 대체합니다.

## 공개 locale 문서

홈·튜토리얼 소개·규칙·저장소 고지는8언어 총56개 정적 HTML(개인정보·약관·동의 문서 포함)로 제공하며 JavaScript 없이 읽을 수 있습니다. `VITE_PUBLIC_SITE_ORIGIN`에 확정된 HTTPS origin을 설정하면 canonical·hreflang·OG URL·sitemap을 생성합니다. 미설정 시 도메인을 추정하지 않고 robots crawl을 차단합니다. 개인/게임/인증 문서는 검색 제외합니다. [SEO 설정과 운영 검수](docs/workflow/seo-configuration.md)를 확인하세요.

배포 전 설정 점검·백업/권리 원장 주기·실제 main/WS 부하와 번들 보고는 [운영 도구 절차](docs/workflow/release-operations.md)를 따릅니다. 실제 계정/장비 검수 증거가 없으면 공개 준비 완료를 선언하지 않습니다.

## 컨테이너 배포 기반

`deploy/compose.yml`은 source 이미지·내부DB·별도 migration/grant·nginx를 구성하며 운영 host 포트를 열지 않습니다. 실제 provider 키·도메인/Tunnel·CMP가 없는 기본 실행은 해당 외부 기능을 활성화하지 않습니다. 파일 secret/비권한·읽기 전용 실행과 종료 대기는 [컨테이너 배포 절차](docs/workflow/container-deployment.md)를 따릅니다. `python3 deploy/tests/smoke.py --browser`는 합성 설정/고유 프로젝트의 실제 Docker·DB·HTTP/WS·Chromium을 검사하고 정리합니다. 실제 호스트·계정·백업/복구·부하 검수는 별도입니다.

## 서버 정상 종료

SIGTERM/SIGINT를 받으면 새 온라인 매칭을 막고 readiness503을 반환하며 기존 판의 입력·재접속은 유지합니다. 진행 중 준비 작업의 정리와 결과 저장의 완료를 최대300초 기다린 뒤 HTTP를 최대5초 정리합니다. 저장 실패·소유권 상실·시간 초과는 오류 종료합니다. 성공 후 남은 CPU worker 정리는 최대2초입니다. 실제 Docker의 종료 대기 설정·운영 장비 검수는 #24에서 별도로 확인해야 합니다. [종료 drain 검증 #208](docs/verification/208-online-shutdown-drain.md).

## 공개 정책과 광고 동의

`/{locale}/privacy`·`/terms`는 운영자가 확정한8언어 문구를 웹 안에서 게시합니다. 자료가 없으면 미게시로 표시합니다. `/consent`에서 Google 동의와 현재 로그인 세션의 통계 수집 선택을 관리하며, 내 정보·게임·로그인 문서에는 Google 태그를 넣지 않습니다. 실제 운영자 설정과 배포 순서는 [출시 체크리스트](docs/workflow/launch-checklist.md)를 따릅니다. 기본 광고는 비활성이며 실제 Google 계정/SDK 검수는 #147에 남습니다.

## 오류 화면

`/{locale}/403`은 접근 권한 안내, `/{locale}/404`와 알 수 없는 문서 주소는 찾을 수 없음 안내를8언어로 제공합니다. 홈·계정 복귀 링크는 원래 query/hash를 지우고, 오류 화면은 검색 제외와 제목/포커스 수명을 관리합니다. 개발·미리보기 서버의 HTML navigation은 실제403/404를 반환하며 운영 nginx/origin 연결은 #24에서 검수합니다. [오류 문서 검증 #192](docs/verification/192-error-pages.md).

## OAuth와 화면 기준

Google·Apple·카카오·네이버는 첫 공개 버전 필수이며 다른 제공자는 어댑터로 추가합니다. 비밀번호를 저장하지 않고 최소 로그인 식별자와 게임용 닉네임만 요구합니다. 이메일·실명·사진·전화 권한은 요청하지 않습니다. Apple 계정 삭제용 credential은 서버에 암호화 보관합니다. 로그인 없이 로컬 봇/튜토리얼/데일리 연습을 제공하고 온라인 대전·공식 기록은 인증합니다.

[인증/개인정보 설계](docs/design/17-auth-privacy.md), [18개 디자인 화면 기준](docs/design/18-design-layout.md), [사용자 지시 기록](docs/workflow/approval-record.md)을 확인합니다. 제공된 design_layout 원본을 보존합니다.

## 작업 흐름

기본 브랜치는 **develop**입니다. milestone+issue→`type/issue-short-slug`→TDD/검증→develop PR→에이전트 리뷰·검사→위임에 따라 squash merge→이슈 종료 확인→다음 작업 순서입니다. #2~14와 OAuth #43~46 및 이후 온라인·공식 데일리·내 정보·PWA·Google 연결·운영 도구 구현을 병합했습니다. #42 실제 OAuth와 #147 광고/정책, #223 실기기·#23~28의 남은 출시/관찰 조건은 [설계 현황](docs/design/19-design-evolution.md)에서 구분합니다. 일별 코드 리뷰는 Git에서 제외한 로컬 `review/YYYY-MM-DD.md`에 기록합니다. main은 선택적 릴리스용으로 보존합니다.

[AGENTS.md](AGENTS.md)는 공통 에이전트 규칙, [CLAUDE.md](CLAUDE.md)는 Claude 진입점입니다. `.agents/skills/`에 설계 검토·TDD·이슈/PR 스킬을 두고 `.claude/`에서 공유합니다. 적용한 pm-skills와 출처는 [skill-usage](docs/workflow/skill-usage.md)에 기록했습니다.

## 개발 실행

Node.js 24.15 이상, 최신 Rust stable, Yarn 4를 사용합니다. Corepack이 package.json의 packageManager 버전을 선택합니다. 의존성 추가에는 버전을 붙이지 않고 최신 안정 릴리스를 받습니다. 설치 결과는 Cargo.lock/yarn.lock에 기록하고 검증/CI는 locked/immutable로 재현합니다. 기존 Yarn 1을 사용하던 환경에서도 아래 corepack enable 뒤 yarn --version으로 프로젝트 버전을 확인합니다. Corepack이 없는 Node 배포판에서는 먼저 npm install --global corepack으로 설치합니다. [전환 결정과 호환성](docs/adr/0078-yarn-workspace.md)을 확인하세요.

도메인이 없어도 로컬 연습·튜토리얼과 PostgreSQL 통합 검증을 실행할 수 있습니다. 저장소 루트에서 아래 OS별 명령을 실행합니다. macOS는 Xcode Command Line Tools, Linux는 C/C++ 빌드 도구·pkg-config·OpenSSL 개발 패키지를 준비합니다. Docker Compose는 아래 실DB 검증에 필요하며 무계정 웹 연습에는 필요하지 않습니다.

### macOS · zsh

```sh
corepack enable
yarn --version
yarn install --immutable
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked
yarn types:check
yarn wasm:build
# 터미널 1: http://127.0.0.1:5173/ko/
yarn dev
```

새 터미널을 열고 저장소 루트에서 API 서버를 실행합니다. 인증·DB 환경변수가 없는 새 셸을 기준으로 합니다.

```sh
# 터미널 2: 기본 127.0.0.1:3000, Ctrl+C로 종료
cargo run --locked -p liar-server
```

### Linux · bash

```sh
corepack enable
yarn --version
yarn install --immutable
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked
yarn types:check
yarn wasm:build
# 터미널 1: http://127.0.0.1:5173/ko/
yarn dev
```

새 터미널을 열고 저장소 루트에서 API 서버를 실행합니다. 인증·DB 환경변수가 없는 새 셸을 기준으로 합니다.

```sh
# 터미널 2: 기본 127.0.0.1:3000, Ctrl+C로 종료
cargo run --locked -p liar-server
```

### Windows · PowerShell 7

```powershell
corepack enable
yarn --version
yarn install --immutable
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked
yarn types:check
yarn wasm:build
yarn dev
# 위 명령은 대기한다. 새 터미널을 열고 저장소 루트에서 아래 명령 실행
# 인증·DB 환경변수가 없는 새 셸: health 서버 (기본 127.0.0.1:3000)
cargo run --locked -p liar-server
```

### PostgreSQL 시작과 환경변수

프로젝트의 재현 가능한 DB 검증은 `tests/compose.postgres.yml`의 PostgreSQL 18을 사용합니다. macOS의 Docker Desktop 또는 Linux의 Docker Engine과 Compose 플러그인을 먼저 실행합니다. 호스트에 PostgreSQL을 따로 설치할 필요는 없습니다.

```sh
# macOS / Linux / PowerShell 공통: 시작·준비 대기
docker compose -f tests/compose.postgres.yml up -d --wait
# 상태 확인
docker compose -f tests/compose.postgres.yml ps
docker compose -f tests/compose.postgres.yml exec -T postgres pg_isready -U liar_test -d liar_test
# 실험 종료 후 중지: DB를 버리지 않고 컨테이너만 중지
docker compose -f tests/compose.postgres.yml stop
# 다음 실험은 다시 up -d --wait
```

DB는 호스트의 `127.0.0.1:54329`에만 열립니다. 아래 검증 예제의 `liar_test`·`development-only`는 이 격리된 개발 DB 전용이며 운영 계정으로 사용하지 않습니다. `down`은 컨테이너를 제거합니다. 이 Compose는 명명된 데이터 볼륨을 지정하지 않으므로 `down` 뒤 다시 `up`하면 기존 데이터가 자동으로 재연결되지 않습니다. 데이터를 이어 쓸 실험은 `stop`을 사용합니다.

이미 설치한 native PostgreSQL을 관리하려면 다음을 사용합니다. macOS의 `postgresql@15`는 기존 설치 예시이며 신규 설치 버전 권고가 아닙니다. 프로젝트의 PostgreSQL 15 호환성은 이 안내로 검증한 것이 아니며 CI 기준은 PostgreSQL 18입니다.

```sh
# macOS: 설치 버전·서비스 확인
brew list --versions
brew services list
# 기존 postgresql@15를 이번 실험 동안 실행 (로그인 자동 시작 등록 없음)
brew services run postgresql@15
pg_isready -h 127.0.0.1 -p 5432
# 중지
brew services stop postgresql@15
```

로그인할 때도 자동 시작하려면 `brew services start postgresql@15`를 사용합니다. `sudo` 없이 현재 사용자로 실행합니다. [Homebrew 서비스 명령](https://docs.brew.sh/Manpage#services-subcommand).

```sh
# Linux: PostgreSQL이 이미 설치되고 postgresql.service를 제공하는 systemd 배포판
sudo systemctl start postgresql
systemctl status postgresql --no-pager
pg_isready -h 127.0.0.1 -p 5432
# 중지
sudo systemctl stop postgresql
```

Linux의 서비스 이름·클러스터 초기화·관리 계정은 설치 패키지에 따라 다릅니다. native DB를 쓸 때에는 먼저 별도 실험용 역할·DB를 만들고 실제 포트/자격 증명으로 URL을 설정합니다. macOS Homebrew의 초기 관리자 계정이 현재 OS 사용자일 때의 최초 1회 예시입니다. 비밀번호는 프롬프트에서 입력합니다.

```sh
createuser --pwprompt liar_dev
createdb --owner=liar_dev liar_dev
# 접속 확인: 비밀번호를 프롬프트에서 입력
psql -h 127.0.0.1 -p 5432 -U liar_dev -d liar_dev -W -c 'SELECT version();'
```

| 환경변수 | 필요할 때와 값 |
|---|---|
| `LIAR_BIND` | API 수신 주소. 미설정 시 `127.0.0.1:3000`. 웹의 Vite 포트와 별개 |
| `DATABASE_URL` | DB 연결 서버·실DB 테스트·인증 E2E. Compose 예시는 `postgres://liar_test:development-only@127.0.0.1:54329/liar_test` |
| `MIGRATION_DATABASE_URL` | migration 실행 시 필수. 개발 예제는 같은 URL, 운영은 별도 DDL 계정 |
| `LIAR_MIGRATIONS` | migration 폴더를 바꿀 때만 설정. 기본 `migrations` |
| `LIAR_PUBLIC_ORIGIN` | 인증을 켤 때 필요한 브라우저 HTTPS origin. 도메인 없는 기본 로컬 실행에서는 미설정 |
| `LIAR_AUTH_CSRF_KEY` | 인증을 켤 때 필수. CSPRNG 32byte의 padding 없는 base64url |
| `LIAR_AUTH_DIGEST_KEYS`, `LIAR_AUTH_VAULT_KEYS` | 인증을 켤 때 둘 다 필수. 각각 독립된 키를 사용하는 JSON keyring. [형식](docs/workflow/oauth-configuration.md) |
| `LIAR_GOOGLE_CLIENT_ID`, `LIAR_GOOGLE_CLIENT_SECRET` | 실제 Google OAuth를 켤 때 둘 다 필요 |
| `LIAR_KAKAO_CLIENT_ID`, `LIAR_KAKAO_CLIENT_SECRET` | 실제 카카오 OAuth를 켤 때 둘 다 필요 |
| `LIAR_NAVER_CLIENT_ID`, `LIAR_NAVER_CLIENT_SECRET` | 실제 네이버 OAuth를 켤 때 둘 다 필요 |
| `LIAR_APPLE_CLIENT_ID`, `LIAR_APPLE_TEAM_ID`, `LIAR_APPLE_KEY_ID`, `LIAR_APPLE_PRIVATE_KEY_FILE` | 실제 Apple OAuth를 켤 때 모두 필요. 알림 연결 시 `LIAR_APPLE_NOTIFICATION_AUDIENCE`도 설정 |

무계정 웹 연습과 DB 없는 health 서버는 위 환경변수 없이 실행합니다. DB를 연결한 서버는 아래 migration을 먼저 수행합니다. 새 빈 DB는 migration이 최초 활성화하며 기존/복구 DB의 격리 오류는 [복구 절차](docs/workflow/recovery-quarantine.md)를 따릅니다. 임의로 활성화하거나 데이터를 삭제해 우회하지 않습니다. 실험용 URL은 현재 터미널에만 설정하고 실제 비밀값은 Git에 저장하지 않습니다. native DB는 `postgres://liar_dev:<URL 인코딩한 비밀번호>@127.0.0.1:5432/liar_dev`처럼 실제 계정·포트로 바꿉니다. serving 바이너리는 `.env` 파일을 자동으로 읽지 않습니다.

macOS · zsh / Linux · bash에서 DB 연결 API 서버를 실행하는 순서입니다. 아래는 인증 변수가 없는 셸과 격리된 Compose DB를 기준으로 합니다. 웹은 별도 터미널에서 `yarn dev`로 실행합니다.

```sh
docker compose -f tests/compose.postgres.yml up -d --wait
export DATABASE_URL='postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
export MIGRATION_DATABASE_URL="$DATABASE_URL"
cargo run --locked -p liar-server --bin migrate
unset MIGRATION_DATABASE_URL
export LIAR_BIND='127.0.0.1:3000'
cargo run --locked -p liar-server
```

Windows · PowerShell 7:

```powershell
docker compose -f tests/compose.postgres.yml up -d --wait
$env:DATABASE_URL = 'postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
$env:MIGRATION_DATABASE_URL = $env:DATABASE_URL
cargo run --locked -p liar-server --bin migrate
Remove-Item Env:MIGRATION_DATABASE_URL
$env:LIAR_BIND = '127.0.0.1:3000'
cargo run --locked -p liar-server
```

Ctrl+C로 API 서버를 종료한 뒤 DB도 멈추려면 `docker compose -f tests/compose.postgres.yml stop`을 실행합니다. 위 설정만으로 실제 로그인·인증 온라인 기능이 켜지지는 않습니다.

광고·CMP·SEO 변수는 기본 로컬 실행에 필요하지 않습니다. `VITE_PUBLIC_SITE_ORIGIN`, `VITE_CMP_PROVIDER`, `VITE_ADSENSE_CLIENT_ID`, `LIAR_CMP_PROVIDER`는 실제 연결을 준비할 때만 각 운영 절차에 따라 설정합니다. 처리량 제한 변수는 아래 권위 서버/로비 설명의 기본값을 사용합니다.

### 내부망 테스트와 도메인 없는 OAuth의 구분

다른 기기에서 웹 연습 화면을 보려면 Vite의 기본 loopback 바인딩을 변경합니다. macOS·Linux에서는 다음처럼 현재 셸 변수에 맥/서버의 실제 내부망 IPv4를 넣습니다. `192.168.0.10`은 교체할 예시입니다.

```sh
lan_ip=192.168.0.10
yarn workspace @liar/web vite --host "$lan_ip" --port 5173 --strictPort
```

다른 기기에서 `http://192.168.0.10:5173/ko/`에 접속하고 호스트 방화벽에서 해당 실행 프로그램/포트의 수신을 허용합니다. Windows PowerShell은 `yarn workspace @liar/web vite --host 192.168.0.10 --port 5173 --strictPort`를 사용합니다. 공유기 포트포워딩은 필요하지 않습니다. PostgreSQL은 loopback을 유지합니다. HTTP 내부망 IP에서는 PWA/SW 등 보안 컨텍스트 기능도 제한됩니다.

이 명령은 웹 연습용입니다. 기본 Vite는 HTTP이고 API/WS 프록시가 없으므로 Rust 서버를 따로 켠 것만으로 같은 origin의 인증·온라인 기능이 연결되지는 않습니다. API/WS를 쓸 때에는 HTTPS 진입점에서 웹과 `/api/`·WebSocket을 함께 프록시해야 합니다.

구매 도메인이 없어도 **같은 맥의 실제 Google 로그인**은 신뢰하는 인증서와 HTTPS localhost 프록시를 별도로 구성하면 시험할 수 있습니다. 예를 들어 진입점이 `https://localhost:8443`이면 `LIAR_PUBLIC_ORIGIN=https://localhost:8443`, Google 승인 리디렉션 URI는 정확히 `https://localhost:8443/api/v1/auth/google/callback`입니다. Vite 기본 포트 5173이 리디렉션 포트를 결정하지 않습니다. Google의 localhost HTTP 예외와 별개로 현재 제품 인증은 HTTPS/Secure cookie를 요구합니다. [Google URI 규칙](https://developers.google.com/identity/protocols/oauth2/web-server#uri-validation).

다른 기기에서 `localhost`는 그 기기 자신을 가리키므로 위 localhost 로그인 구성을 휴대폰 내부망 로그인으로 사용할 수는 없습니다. 아래 인증 E2E는 구매 도메인·Google 키 없이 HTTPS localhost의 시험 제공자와 실제 DB를 사용합니다. 저장소의 시험 인증서·제공자 대체 경로는 실제 OAuth 실행 설정으로 재사용하지 않습니다.

현재 웹은 제공된 디자인의 홈·규칙·언어·접근성 설정·실제 로컬 봇/학습·UTC 데일리를 제공합니다. `/ko/`, `/en/` 등8언어 URL을 사용하며 OAuth 계정·빠른/친구 온라인 대전 화면을 제공합니다. 재접속·영속 장애 복구·고정 결과 조회를 제공하며 공식 데일리 도전·하트비트·첫 완료 검증·본인 결과/신뢰별 공유와 로그인 없는 두 순위 화면을 제공합니다. 정책·운영 연결은 후속 이슈에서 진행합니다. 첫 방문은 튜토리얼을 시작하고 skip/replay할 수 있습니다. `/ko/practice?difficulty=easy`의 난이도는 easy/normal/hard이며 계정을 만들지 않습니다. 실제 사람의 30초 이해·재미는 #27 관찰 전까지 미확인입니다. 서버 OAuth 설정은 준비됐으며 실제 키·제공자 등록/실계정 검수는 #42 외부 준비 항목입니다. 디자인 토큰 변경은 `yarn tokens:generate`, 형식 검사는 `yarn format:check`로 실행합니다.

## 오프라인 확인

처음 배우는 사용자는 `/{locale}/tutorial`(한국어 `/ko/tutorial`)에서 숫자·대각선 이웃·깃발·모드 조작의 기초를 읽고 실제 열기→공격→지목/반사를 연습할 수 있습니다. 첫 단계에는 설명이 펼쳐지고 진행 뒤 접히며, 다시 펼치기·재학습·건너뛰기를 지원합니다. `/ko/rules`의 규칙 화면에도 같은8언어 안내가 있습니다. 계정이나 광고 없이 이용하며 실제 초보자의 이해·30초 목표는 #27에서 관찰할 항목입니다. [초보자 안내 검증](docs/verification/163-beginner-tutorial-basics.md).

`/{locale}/learn`의 튜토리얼 소개는 로그인 없이 읽는8언어 공개 문서입니다. 읽는 동안 학습을 완료 처리하지 않으며 명시 시작 링크로 실제 `/tutorial` 연습에 들어갑니다. 규칙 화면과 footer에서 열 수 있습니다. [소개 문서 검증 #204](docs/verification/204-tutorial-guide-document.md).

`yarn build` 뒤 `yarn workspace @liar/web preview --port 4173`으로 production을 연다. 설정의 캐시 준비를 확인한 뒤 연결을 끊으면 저장된8언어·WASM·로컬 봇/데일리를 이용할 수 있다. 개발 서버5173에서는 SW를 켜지 않는다. 최초 미캐시 offline 방문은 지원하지 않으며 브라우저가 캐시를 지울 수 있다. 업데이트는 열린 모든 탭이 홈으로 돌아온 뒤 버튼으로 적용한다. 설정에서 공개 cache와 개인 기록/제출 대기를 각각 삭제할 수 있다. 제출 후보는 미검증이며 설정의 현재 계정 확인 후 명시 전송한다. 로그인/연결 복구만으로 자동 제출하지 않고 서버 검증 뒤 pending만 제거하며 개인 기록은 유지한다. 공식 도전은 데일리의 링크에서 계정을 명시 확인해 시작하며 완료 후보를 먼저 보존하고 자동 검증 제출한다. 실패하면 같은 시도를 명시 재전송하며 첫 서버 기록을 유지한다. 본인 완료·nullable 서버 시간과 로컬 시간을 구분한다. 공개 두 순위는 로그인 없이 조회한다.

## 검증

[OAuth 운영 설정](docs/workflow/oauth-configuration.md)은 키 없는 비활성 실행·secret 변수·최소 callback/권한과 실제 계정 검수의 한계를 기록합니다. 실계정 검수 #42를 테스트 fixture 성공으로 대체하지 않습니다.

인증 기반과 실DB/coverage 결과는 [#43 검증](docs/verification/43-auth-foundation.md)을 확인합니다. 네 제공자와 로그인 HTTP는 [#44 검증](docs/verification/44-oauth-providers-http.md)에 기록합니다. 계정 권리는 [#45 검증](docs/verification/45-account-rights-apple-revocation.md)에 기록하며 계정 화면은 [#46 검증](docs/verification/46-oauth-account-ui.md)을 확인합니다. Migration은 serving 시작과 별도로 실행하며 운영에서는 DDL 계정과 DML 계정을 분리합니다. 필수/선택 raw 정리의 SKIP LOCKED에는 각 raw 테이블의 SELECT/DELETE와 최소 UPDATE(id) 열 권한이 필요합니다. payload UPDATE·DDL 권한은 주지 않고 id 변경도 불변 trigger가 거절합니다. 아래는 격리된 테스트 DB 예시입니다.

통합 검사는 PowerShell 7의 `pwsh`가 필요합니다. macOS·Linux에서도 설치 후 `pwsh -File scripts/check.ps1`로 실행합니다. 현재 스크립트 내부의 `yarn docs:check`는 `python` 이름을 사용하므로 `python --version`도 확인합니다. `python3`만 있는 환경에서 문서만 검사할 때는 아래 개별 명령을 사용합니다. 이 저장소에는 `check.sh`가 없습니다.

```sh
# macOS · zsh / Linux · bash: 문서·Mermaid 검사
python3 scripts/validate_docs.py
node scripts/check_mermaid.mjs .
# 전체 통합 검사: 별도로 설치한 PowerShell 7 필요
yarn playwright install chromium
pwsh -File scripts/check.ps1
```

macOS · zsh / Linux · bash의 실DB 검증입니다. 아래 URL은 위 Compose 전용입니다. native DB를 쓰면 URL을 바꾸고 `docker compose` 시작·종료 명령을 생략합니다.

```sh
docker compose -f tests/compose.postgres.yml up -d --wait
export DATABASE_URL='postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
export MIGRATION_DATABASE_URL="$DATABASE_URL"
cargo run --locked -p liar-server --bin migrate
unset MIGRATION_DATABASE_URL
cargo test --locked -p liar-server --test postgres -- --ignored
# coverage 도구는 최초 1회 설치
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
mkdir -p .tmp
cargo llvm-cov --locked -p liar-server --tests --ignore-filename-regex '[/\\](tests|examples)[/\\]' --json --output-path .tmp/auth-coverage.json -- --include-ignored
python3 scripts/check_auth_coverage.py .tmp/auth-coverage.json
# 아래 인증 E2E도 실행할 경우 DB를 켜두고, 모두 마친 뒤 중지
docker compose -f tests/compose.postgres.yml stop
unset DATABASE_URL
```

Windows · PowerShell 7의 동일한 검증입니다.

```powershell
yarn playwright install chromium
pwsh -File scripts/check.ps1
# 실제 DB 통합 (개발용 loopback DB, 운영 DB는 host 포트 없음)
docker compose -f tests/compose.postgres.yml up -d --wait
$env:DATABASE_URL = 'postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
$env:MIGRATION_DATABASE_URL = $env:DATABASE_URL
cargo run --locked -p liar-server --bin migrate
Remove-Item Env:MIGRATION_DATABASE_URL
cargo test --locked -p liar-server --test postgres -- --ignored
# 실제 DB가 실행된 환경에서 인증 coverage (entry point 포함)
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
New-Item -ItemType Directory -Force .tmp | Out-Null
cargo llvm-cov --locked -p liar-server --tests --ignore-filename-regex '[/\\](tests|examples)[/\\]' --json --output-path .tmp/auth-coverage.json -- --include-ignored
python scripts/check_auth_coverage.py .tmp/auth-coverage.json
docker compose -f tests/compose.postgres.yml stop
Remove-Item Env:DATABASE_URL
```

운영자 콘솔은 공개 게임과 따로 빌드합니다. 아래 명령은 시험용 PostgreSQL에 임시 데이터베이스를 만들고 끝나면 지웁니다.

```bash
yarn build:admin
yarn test:e2e:admin                      # 실제 운영자 API + 가상 패스키 브라우저 시험
node scripts/start-admin-fixture.mjs     # 직접 써 보기: https://localhost:8444
curl -k -X POST https://localhost:8444/__fixture/bootstrap   # 최초 owner 초대 코드
```

`yarn docs:check`, `yarn lint/typecheck/test/build/test:e2e`는 각 script를 개별 실행합니다. `yarn build`는 공개 WASM도 생성하며 `wasm:generate`/`fixtures:generate`는 Rust 계약 변경 시 생성 선언/재생 fixture를 갱신합니다. freshness와 실제 Chromium 재생을 검사합니다. 2026-12-22 사용자 지시로 GitHub Actions를 중지했으므로 현재는 [관련 로컬 검사](docs/workflow/git-workflow.md#github-actions-사용-중지)와 contribution gate 및 코드 리뷰를 완료한 뒤 develop에 병합합니다. DB 없는 기본 cargo test에서 무시되는 PostgreSQL 테스트를 통과로 계산하지 않습니다.

서버 사양·실측 요금·도메인·OAuth 키·광고/CMP 승인·정책 운영자 정보는 [외부 준비 목록](docs/workflow/external-inputs.md)에 기록합니다. 필요한 입력을 만들지 않고 독립적인 개발은 계속합니다.

코어는 거짓말 없는 생성 인증과 온라인 간파 검증을 분리합니다. [#5 검증 결과](docs/verification/05-generation-solver.md)는 작은 판 전수·seed corpus·개발 PC release 벤치의 실제 근거입니다. 아직 #6 공정성이나 미니 PC 성능 검증을 대신하지 않습니다.

macOS · zsh / Linux · bash:

```sh
mkdir -p .tmp
cargo run --locked --release -p liar-core --example generate_bench -- 10000 .tmp/generation.csv
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --locked -p liar-core --tests --ignore-filename-regex '[/\\](tests|examples)[/\\]' --fail-under-lines 95
```

Windows · PowerShell 7:

```powershell
New-Item -ItemType Directory -Force .tmp | Out-Null
cargo run --locked --release -p liar-core --example generate_bench -- 10000 .tmp/generation.csv
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --locked
cargo llvm-cov --locked -p liar-core --tests --ignore-filename-regex '[/\\](tests|examples)[/\\]' --fail-under-lines 95
```

## 계정 화면 검증

[#66 OAuth 초대 복귀](docs/verification/66-oauth-invitation-return.md)는 `/{locale}/login?return_path=friends&code=ABCD2345`의 canonical 초대를 서버5분 인증 거래에 보존한다. callback·nickname·tutorial 뒤 같은 code로 friends에 돌아가고, 소비된 취소/실패에서도 안전한 새 로그인 재시도를 제공한다. 실제 로비/온라인 화면은 #70/#72에서 연결했다.

`/{locale}/login`, `/onboarding`, `/me/account`에서 네 제공자·닉네임·연결/해제·로그아웃·삭제를 제공한다. 본인 전적·현재 동의는 내 정보에서 확인하며 파일 다운로드는 제공하지 않는다. 실제 제공자 키/등록/계정 확인은 #42이며, 키가 없는 실행에서도 무계정 연습은 가능하다. 공식 제출은 데일리의 공식 도전 또는 설정의 명시 대기 제출을 사용하며 친구 초대의 실제 OAuth 왕복은 #66/#72에서 검증했다.

내 정보는 유효한 현재 세션으로 최소 계정 정보·최근90일 본인 온라인/공식 데일리 기록·현재 동의 상태를 조회한다. 닉네임이 없어도 가능하고 일반 조회에는 반복 재인증이 필요하지 않다. 전적은 서버 전체 요약과20개 페이지로 표시하고 raw replay는 제공하지 않는다. 오류·취소·세션/계정 변경 시 개인 스냅샷을 비우며, 민감한 계정 변경의 최근 재인증은 유지한다. [ADR0081](docs/adr/0081-my-info-and-export-removal.md)·[조회 API 검증](docs/verification/177-my-info-read-api.md)·[화면 검증](docs/verification/178-my-info-pages.md)을 확인한다.

위의 격리된 PostgreSQL 테스트 DB가 실행되고 `DATABASE_URL`이 설정된 환경에서 아래를 실행한다. 실제 제품 router와 DB를 사용하고 외부 제공자 proof만 시험 port로 대체한다. 저장소의 HTTPS 키는 공개된 loopback 시험 전용이며 운영 키로 사용하지 않는다.

macOS · zsh / Linux · bash:

```sh
docker compose -f tests/compose.postgres.yml up -d --wait
export DATABASE_URL='postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
export MIGRATION_DATABASE_URL="$DATABASE_URL"
cargo run --locked -p liar-server --bin migrate
unset MIGRATION_DATABASE_URL
yarn playwright install chromium
yarn build
yarn playwright test --project auth
docker compose -f tests/compose.postgres.yml stop
unset DATABASE_URL
```

Windows · PowerShell 7:

```powershell
docker compose -f tests/compose.postgres.yml up -d --wait
$env:DATABASE_URL = 'postgres://liar_test:development-only@127.0.0.1:54329/liar_test'
$env:MIGRATION_DATABASE_URL = $env:DATABASE_URL
cargo run --locked -p liar-server --bin migrate
Remove-Item Env:MIGRATION_DATABASE_URL
yarn playwright install chromium
yarn build
yarn playwright test --project auth
docker compose -f tests/compose.postgres.yml stop
Remove-Item Env:DATABASE_URL
```

DB 환경변수가 없는 기본 로컬 실행은 DB 없는 브라우저 프로젝트만 검사하고 auth project는 실행하지 않는다. CI는 별도 PostgreSQL18을 실행하여 HTTPS 계정·내 정보·8언어 초대·빠른/친구 대전·실제 WS·취소·철회·재접속·OS 재시작 후 새 브라우저 결과 발견·양쪽 이탈 시험을 포함한 전체 브라우저 프로젝트를 실행한다. [#70 빠른 대전](docs/verification/70-online-quick-match-ui.md), [#72 친구 방](docs/verification/72-friends-room-ui.md), [#105 최신 결과 검증](docs/verification/105-latest-personal-result.md), [#107 통합 출구](docs/verification/107-reconnect-integration-exit.md)를 확인한다. [#85 업데이트 진단](docs/verification/85-offline-update-observation.md)은 기존 SW 간헐 실패 #83의 trace를 보존하며 원인 해결을 뜻하지 않는다.

단위 테스트는 순수 포트의 Node 환경과 실제 DOM의 jsdom 환경을 구분한다. [#84 준비·DOM 조회 검증](docs/verification/84-unit-arrangement-observation.md)은 기존 시간 제한과 접근성 단언을 유지한 실행 결과와 한계를 기록한다.

[#68 세션 인증 요청 포트](docs/verification/68-authenticated-web-requests.md)는 온라인 조회의 전/후 bootstrap·fresh CSRF와 취소/late reply를 제공한다. 실제 로비/WS 화면은 #70/#72에서 연결했다. #74 재접속 입력 순번 계약은 ADR0035를 따른다.

[#76 상대 재연결 유예](docs/verification/76-opponent-reconnect-grace.md)는 서버가 계산한 상대의 연결 유예를8언어로 보드 위에 표시한다. 표시가0이어도 서버 결과를 기다리고, 상대가 복귀하면 같은 판을 이어간다. 본인 자동 재연결과 서버 재시작 복구는 #18 후속 작업이다.

[#78 세션 복구 후보](docs/verification/78-session-recovery-candidate.md)는 offline 시 공개 계정/요청 권한을 차단하고 최대30초 메모리 후보만 보존한다. 원래 account/session의 fresh proof에 성공해야 복원되며 중단 전 데일리 제출의 늦은 응답은 기록을 지우지 않는다. WS 자동 backoff·미확인 입력 재전송은 다음 #18 하위 작업이다.

## 권위 서버와 WebSocket

[#82 본인 완료 결과 조회](docs/verification/82-authenticated-personal-result-read.md)는 `POST /api/v1/results`에 `{v:1,match_id}`를 보내 저장된 본인 결과만 조회한다. 인증 쿠키·Origin·CSRF·닉네임이 필요하며 90일 미만의 본인 참여 결과만 반환한다. 상대 식별자/통계·seed·보드·현재 rules는 없다. 조회 전후 세션을 확인하고 철회 중 응답을 차단한다. 없는/타 계정/삭제/만료 결과의 같은404를 진행 상태나 승패로 추정하지 않는다. 웹 소비·서버 재시작 복구는 후속 #18이다. `LIAR_RESULT_AUTHORITIES=64`, `LIAR_RESULT_REQUESTS=16`은 개발 기본값이고 각각1..20000/1..256만 허용한다. 전체 IO2초·session/account 초당20회 상한은 #26의 실측을 대신하지 않는다.

[#80 제한된 자동 재연결](docs/verification/80-bounded-online-reconnect.md)은 끊김 동안 읽기 전용 보드를 유지하고 최대30초 자동 복구를 시도한다. 같은 세션의 새 snapshot 뒤 메모리 미확인 명령을 같은 UUID로 재전송한다. 서버 재시작 복구·결과 조회는 후속 #18이다.

[#16 검증과 제한](docs/verification/16-authoritative-match-actor.md)을 확인한다. 인증 설정을 갖춘 서버는 `/api/v1/ws`에 정확한 Origin·서비스 쿠키·닉네임이 있는 계정만 허용한다. `POST /api/v1/lobby`의 인증 큐/친구방에서 배정된 계정이 게임 WS를 연결한다. 서버가 seed/정답을 소유하며 클라이언트에 공개 projection만 보낸다. 웹의 로비/온라인 화면은 #70/#72에서 연결했고 자동 재접속은 [#80 검증](docs/verification/80-bounded-online-reconnect.md)에 연결했다.

개발 제한의 기본값은 매치16/mailbox64/송신16/proof2/물리 연결32이며 `LIAR_ONLINE_MATCHES`, `LIAR_ONLINE_MAILBOX`, `LIAR_ONLINE_OUTGOING`, `LIAR_ONLINE_PROOF_WORKERS`, `LIAR_ONLINE_CONNECTIONS`로 설정한다. 잘못된 값은 시작을 거절한다. 이 값은 미니 PC 출시 성능의 실측 결과가 아니며 #26에서 admission을 결정한다. 최종 결과는 새 migration으로 저장하고 닉네임·세션을 복사하지 않는다. 계정 삭제는 참여 기록을 제거하며 retry로 복원하지 않는다.

매칭의 [원자 큐·친구방 정책](docs/verification/52-atomic-lobby-policy.md)과 [비공개 인증 보드 공급 포트](docs/verification/54-private-certified-board-pool.md)를 준비했다. 보드 풀은 생성/저장 수와 대기를 제한하며 게임 countdown은 보드 소비 뒤 시작한다. 인증 로비/초대 화면은 #64/#66/#70/#72에서 연결했다.

[온라인 봇 driver](docs/verification/56-public-observation-online-bot.md)는 공개 Projection과 독립 행동 RNG만으로 core의3난이도를 실행하고 기존 actor에서 입력·결과를 직렬 적용한다. 생성 CPU와 달리 봇 계산도 별도 worker 상한을 가지며 늦은 결과/내부 실패를 처리한다. 공개 로비의 인증 전송·화면/main은 #64/#70에서 연결했다.

[실제 매치 조립](docs/verification/58-atomic-lobby-match-composition.md)의 내부 LobbyService는 큐/친구방 예약→제한된 준비→registry/core bot을 연결한다. core의 준비와 시작을 나누어 준비 완료 시각부터 전체 countdown을 받고, 취소/만료된 generation의 결과를 버린다. 공개 로비의 인증 전송·초대 OAuth·화면/main은 #64/#66/#70/#72에서 연결했다.

[로비 세션 권한](docs/verification/60-session-bound-lobby-admission.md)은 별도 공유 lease와 합성 철회 barrier로 대기/준비 중 logout·삭제·expiry를 적용한다. 두 참여자의 검증과 실제 registry 생성은 같은 authority lock에서 수행하고 유효 상대의 순서/방을 복구한다. 최초 WS·공개 HTTP/main·초대/화면은 #62/#64/#66/#70/#72에서 통합했다.

[최초 게임 연결](docs/verification/62-initial-match-connection-lifecycle.md)은 실제 로비 배정 뒤 actor가 각 인간의 초기 세션 권한을 소유한다. 시작 기한까지 모두 처음 연결하지 않거나 그 전에 철회/만료되면 Rust core의 시작 전 취소로 종료한다. 공개 HTTP/main·초대/8언어 화면은 #64/#66/#70/#72에서 연결했다.

[인증 로비 HTTP와 실행 구성](docs/verification/64-authenticated-lobby-http-runtime.md)은 `POST /api/v1/lobby`에 `{v:1,command:{type:"status"}}` 등 Rust→TS 계약을 제공한다. 모든 호출에 Origin·session-bound CSRF·닉네임을 요구하고 동시 read/2초 deadline·세션/계정 rate·room_join5회/분을 적용한다. main은 실제 비공개 보드/core bot과 두 권한의 합성 철회를 연결한다. OAuth 초대·8언어 로비/온라인 화면은 #66/#70/#72에서 연결했다.

로비 개발 기본값은 `LIAR_LOBBY_CAPACITY=32`, `LIAR_LOBBY_WORKERS=2`, `LIAR_LOBBY_AUTHORITIES=64`, `LIAR_LOBBY_REQUESTS=16`, `LIAR_BOARD_CAPACITY=4`, `LIAR_BOARD_WORKERS=1`, `LIAR_BOT_WORKERS=2`다. 잘못된 구성은 시작을 거절한다. auth 설정이 없으면 로비는 unavailable이며 무계정 연습은 유지한다. 이 상한은 #26의 미니 PC 실측을 대신하지 않는다.

[#89 저장 결과 확인](docs/verification/89-personal-result-web.md)은 연결 복구 실패/저장 알림 유실 후 현재 메모리 판의 본인 결과를 명시 조회한다. 전후 인증 proof와 최소 본인 통계·8언어 화면, 실제 actor 정리 뒤 PG/HTTPS 검증을 포함한다. 새로고침 후 판 발견과 영속 재시작은 #103/#105에 연결했고 #107에서 상위18 통합 출구를 감사한다.

[#91 인증 복구 관측](docs/verification/91-auth-recovery-observation.md)은 실제 HTTPS 철회 응답의 관측 수명을 앱의 권한 폐기와 분리해 검사한다. #89/PR90은 병합·종료했으며 CI의 기존 flaky 두 건과 로컬 재시도0 결과를 구분해 기록했다.

[#93 미확인 결과 계약](docs/verification/93-unknown-result-details.md)은 비정상 종료로 최종 수치를 알 수 없을 때 elapsed/본인 통계를 null로 표현한다. 숫자를 추측하지 않으며 실제 재시작 복구는 #103/#105에서 검증했다.

[#95 결과 응답 관측](docs/verification/95-result-response-observation.md)은 실제 서버 본문을 앱에 전달하기 전에 관측하여 늦은 CDP 본문 조회 의존을 제거한다. #93/PR94은 병합·종료됐고 최초 CI flaky 기록을 보존했다.

[#97 온라인 저장 소유 연결](docs/verification/97-online-storage-owner.md)은 전용 DB 연결의 소유 lock과 결과 write를 함께 관리하고 소유권 상실 시 서비스를 종료한다. 기존 단일 인스턴스를 종료한 뒤 교체하며 실제 journal/재시작 결과 복구는 후속이다. #95/PR96은 병합·종료됐다.

[#99 결과 보존 기준](docs/verification/99-result-retention-anchor.md)은 실제 저장 시각과90일 보존 기준을 분리한다. 현재 정상 결과 JSON/화면은 유지하고 영속 journal 복구가 보존 기간을 다시 시작하지 않도록 준비한다. #97/PR98은 병합·종료됐다.

[#101 영속 journal 저장 foundation](docs/verification/101-active-match-journal.md)은 typed 입장/종료/시작 전 unknown abort 저장 경계를 검증한다. 공개 lobby/main 구성 전환과 실제 OS 재시작 통합은 후속이다. #99/PR100은 병합·종료됐다.


[#103 durable 입장](docs/verification/103-durable-lobby-admission.md)은 실제 lobby/main/HTTPS의 journal ACK 뒤 대전을 공개하고 정상 취소 기록을 명시 정리한다. 실제 main OS kill/restart에서 unknown abort/null 세부 수치/seed 없음·원래 보존 기준·정확히 한 번과 known 결과 불변을 검증했다. 새로고침 후 본인 결과 발견은 #105에서 연결했고 상위18 출구 감사는 #107에서 진행한다.


[#105 최신 본인 결과 발견](docs/verification/105-latest-personal-result.md)은 홈의 최근 결과 링크나 `/{locale}/results`에서 ID 없이 인증된 최신 결과를 찾는다. `POST /api/v1/results/latest`의 입력은 `{v:1}`이며 실제 없는 경우만200/null이다. 기존 ID 조회와 같은 권한·상한을 적용하고 일반 브라우저 저장소에 대전ID를 보관하지 않는다. 실제 OS 재시작 뒤 새 브라우저와8언어·PC/mobile을 검증했다. 실행 근거와 외부/운영 출구는 별도 기록한다.

[#107 양쪽 이탈 통합 검증](docs/verification/107-reconnect-integration-exit.md)은 실제 서버 EOF 둘을 관측한 뒤 abandoned 무승부를 SQL에 저장하고, 인증 쿠키만 받은 새 브라우저에서 본인 최신 결과를 찾는다. abandon은 기존 completed:true, 서버 장애 abort는 false다. 추가 clock·실제 OS 재시작 후에도 결과/시각/본인 통계가 유지되는지 검사하며, 상위18은 해당 PR 병합·이슈 종료 후 최종 종료한다. 원인 미확정83과 외부OAuth42/장비26/사람27·물리삭제/백업25는 별도다.


[#120 서버 시간 영속화·당시 파일 제공 검증](docs/verification/120-daily-time-persistence-and-export.md)은 sealed proof의 첫 서버 시간을 불변 저장한 근거다. 본인 nullable verified_elapsed_ms는 현재 #177/#178 조회에서 확인한다. 기존 completion-only 기록은 NULL로 유지하며 새 time으로 승격하지 않는다. 인증 시간 HTTP는 #122, 공개 두 순위는 #124에서 이어진다.


#122의 [인증 데일리 시간 HTTP](docs/adr/0057-authenticated-daily-timing-http.md)는 고정 POST `/api/v1/daily/start`, `/heartbeat`, `/submit-timed`를 제공한다. 서버 현재 UTC/accepted snapshot·동일 세션 권위·15초 권장 heartbeat/45초 gap·단조 clock/TTL을 적용하고, 시간 proof 없는 유효 replay는 완료만 기록한다. 저장된 첫 nullable 시간은 retry/Practice에서 불변이다. `LIAR_DAILY_TICKETS`는 기본64/엄격1..20000이며 HTTP와 로그아웃/삭제는 같은 registry/barrier를 사용한다. migration을 먼저 적용하고 serving을 시작한다. [실행 검증122](docs/verification/122-authenticated-daily-timing-http.md).

#124의 [공개 두 순위 조회](docs/adr/0058-public-daily-rankings.md)는 POST `/api/v1/daily/rankings`에 `{v:1,date:"2026-10-07",seed_version:1}`을 받는다. 같은 origin의 JSON 요청에 쿠키·CSRF·로그인은 필요하지 않다. accepted metadata와 시간/완료 목록 각50개·has_more를 반환한다. 서버 검증 시간과 완료/오류를 분리하고 현재 닉네임만 공개하며 client 시간과 타인의 ID/replay는 제외한다. 입력4KiB/응답64KiB, 공개 동시 요청2/global20초당/2초와 인증 API의 공유 CPU 예산을 적용한다. forward migration202610120002를 serving 전에 적용한다. 명시 공식 시작·순위 화면과 대기 제출은 다음 순차 이슈다. [실행 검증124](docs/verification/124-public-daily-rankings.md).


#126의 [확정 규칙 WASM 초기화](docs/adr/0059-accepted-daily-core-initialization.md)는 `DailySession.withRules(date, seed_version, rules_json)`과 선택적 `DailyCore.init(date, seed_version, rules)`를 제공한다. Rust의 strict16KiB/규칙 검증으로 서버 accepted snapshot의 동일 판을 시작하며 기본 연습과 기존 두 인자 init는 유지한다. 명시 공식 시작/heartbeat/순위 UI·대기 제출은 후속이다. [검증126](docs/verification/126-accepted-daily-core-initialization.md).

#143: [권위 NSM/D7 snapshot 설계](docs/adr/0067-authoritative-metric-snapshots.md)와 [실행 검증](docs/verification/143-authoritative-metric-snapshots.md). 익명13개월 보존/운영조회는 후속이다.

#145: [익명 집계13개월/운영 설계](docs/adr/0068-anonymous-metrics-retention-and-operations.md)와 [검증](docs/verification/145-anonymous-metrics-retention-and-operations.md).

운영 조회는 비공개 `DATABASE_URL` 환경을 준비한 로컬에서 `cargo run --locked -p liar-server --bin metrics -- read weekly_nsm YYYY-MM-DD`를 사용한다. 명시 갱신은 `refresh d7 YYYY-MM-DD`이며 collection/30일/Clock/capacity가 부족하면 오류를 반환한다. 기간은 실제 UTC 월요일 또는 cohort 날짜로 바꾼다. `available/missing/expired`, 실제 계산시각·표본·nullable D7·stale를 구분한다. [운영/권한](docs/design/16-observability-ops.md), [설정](docs/workflow/oauth-configuration.md)을 따른다. 로컬 전체 E2E는 고정 fixture Clock 때문에 매 실행 새 검증 DB를 사용하고 이전 DB/실패 trace는 보존한다.
