# 23. 운영자 콘솔 기능·데이터·흐름

> 2026-12-21 사용자 요청 · #260 · FR19~24, NFR01/02/05/06/07/08 · US19~30 · TS46~55 · [ADR0112](../adr/0112-operator-console-scope-and-enforcement.md) · [운영자 콘솔 PRD](../product/22-operator-console-PRD.md)
> [설계22](22-operator-service.md)·[ADR0111](../adr/0111-operator-network-and-service.md)의 망 분리와 독립 운영자 서비스 방향을 구체화한다. 구현은 [단계](#구현-단계와-검증)별 이슈로 진행하며, 끝난 부분은 [#264 인증 서버 검증](../verification/264-operator-access-server.md)처럼 검증 기록에서 확인한다. 실제 Tailscale 연결과 기기 패스키 확인은 P6에 남는다. 2026-12-27 [ADR0114](../adr/0114-operator-passkey-only-sign-in.md)로 Google 로그인을 없애고 초대 코드·패스키 전용으로 바꿨다(#321 설계, #322 구현).

사용자는 채팅에서 다음을 선택했다. ① 기능은 조회 4종·이용자 제재·공지/점검 모드·방/매치 관리와 일반적인 게임 운영 기능 전부 ② 운영자 접근은 Tailscale과 패스키 ③ 역할은 viewer/moderator/owner 3단계. 제품 불변 조건(결제 없음·최소 수집·서버 전용 seed/정답·게임 중 광고0·8언어)과 충돌하는 일반 운영 기능은 아래 [제외 범위](#범위와-제외)에 이유를 남긴다.

## 목차

[범위](#범위와-제외) · [전체 구성](#전체-구성) · [디렉터리](#저장소-디렉터리) · [화면](#화면-구성) · [역할](#역할과-권한) · [요청 처리](#요청-처리-파이프라인) · [인증](#운영자-인증) · [내부 ops API](#운영-명령과-내부-ops-api) · [기능별 설계](#기능별-설계) · [ERD](#데이터-모델) · [불변 조건](#보안개인정보공정성-불변-조건) · [배포](#배포-구성) · [구현 단계](#구현-단계와-검증)

## 범위와 제외

| 모듈 | 요구 | 내용 | 최소 역할 |
|---|---|---|---|
| 접근·계정 | FR19 | Tailscale 사설 접근, 초대 코드로 등록한 패스키(사용자 이름 없는 로그인), 초대·복귀 초대·역할·비활성화, 세션 철회, 감사 조회 | 로그인 viewer · 관리 owner |
| 운영 조회 | FR20 | 대시보드(실시간 상태), 제품 통계(NSM/D7), 이용자 검색·상세, 매치 결과 조회, 데일리 현황, 백업·복구·작업 현황 | viewer |
| 제재·기록 | FR21 | 닉네임 초기화, 이용 정지(기간/영구), 순위 제외, 데일리 기록 무효화·복원, 해제. 게임 서버가 집행 | moderator (영구는 owner) |
| 신고 | FR22 | 플레이어의 닉네임·방 이름·비매너 신고(사유 코드만), 운영자 신고 큐·처리 | 제출 player · 처리 moderator |
| 공지·점검·스위치 | FR23 | 8언어 공지 게시/예약/철회, 점검 예약과 새 입장 일시 중지, 기능 스위치 | 공지 moderator · 점검/스위치 owner |
| 방·매치 운영 | FR24 | 실시간 방·매치 목록, 대기 방 강제 종료·방 이름 초기화, 진행 매치 무효 종료 | moderator (무효 종료는 owner) |

**제외하는 일반 운영 기능과 이유**

| 기능 | 제외 이유 |
|---|---|
| 결제·환불·아이템/재화 지급·쿠폰·우편함 | 결제·코스메틱·재화가 없음(제품 불변 조건) |
| 채팅 모니터링·욕설 필터 관리 | 게임에 채팅이 없음. 자유 입력은 닉네임·방 이름뿐이며 신고/제재로 다룸 |
| 이메일·푸시 발송, CS 티켓 | 연락처를 수집하지 않음. 공지는 게임 내 배너로만 전달 |
| 이용자 대리 로그인(impersonation) | 세션 탈취와 동일한 위험, 권리/감사 경계 훼손 |
| 진행 중 판의 seed·지뢰·상대 보드·lie 원본 열람, 결과 직접 수정 | 서버 권위·공정성 위반. 결과 변경은 무효 종료와 기록 무효화로만 |
| 임의 SQL·쉘·Docker 제어·백업 복원 실행 | 설계22의 금지 경계. 복구는 기존 호스트 절차 유지 |
| 규칙/튜닝 값 실시간 편집 | FR15 재현성(버전·hash 고정). 변경은 저장소 PR과 배포로만. 콘솔은 현재 버전·hash만 표시 |
| 계정 삭제 대행 | 본인 확인 수단이 OAuth뿐. 사용자가 내 정보에서 직접 삭제 |

## 전체 구성

```mermaid
flowchart LR
    subgraph Internet["인터넷"]
        Player["게임 이용자 브라우저"]
        OpDevice["운영자 기기 · tailnet 가입"]
    end
    subgraph Edge["Edge망 - DMZ 역할"]
        CFD["cloudflared"] --> GameNginx["게임 nginx"]
    end
    subgraph Game["게임 서비스망"]
        Server["Rust 게임 서버"]
        OpsListener["내부 ops listener · 별도 포트"]
        Server --- OpsListener
    end
    subgraph Mgmt["운영자망"]
        TS["tailscale serve · HTTPS"] --> AdminWeb["admin-web nginx · 정적 SPA"]
        AdminWeb --> AdminApi["admin-server · axum"]
    end
    subgraph Data["데이터망"]
        PG[("PostgreSQL")]
    end
    Player -->|"HTTPS WSS"| Cloudflare["Cloudflare"] --> CFD
    GameNginx -->|"게임 HTTP WS"| Server
    OpDevice -->|"WireGuard 사설 연결"| TS
    AdminApi -->|"서명된 ops 요청"| OpsListener
    Server -->|"liar_app"| PG
    AdminApi -->|"liar_admin_auth · ops_admin"| PG
    AdminApi -->|"liar_admin_read · ops_read view"| PG
```

- 게임 데이터의 **변경은 모두 게임 서버가 수행**한다. admin-server는 게임 테이블에 쓰기 권한이 없고, 운영 명령을 내부 ops listener로 보낸다. 같은 판정 규칙이 두 곳에 생기지 않고 메모리 상태(대기열·방·진행 판)와 DB가 함께 바뀐다.
- admin-server는 운영자 계정·세션·감사(`ops_admin` schema)만 직접 쓰고, 게임 데이터는 `ops_read` schema의 제한 view로만 읽는다.
- 게임 서버는 `ops_admin`을 읽거나 쓸 수 없고 admin-server로 연결을 시작하지 않는다.

## 저장소 디렉터리

같은 모노레포 안에서 운영자 코드를 별도 workspace member로 분리한다. 공개 게임 빌드와 운영자 빌드는 산출물·이미지·DTO 생성 경로를 공유하지 않는다.

```text
search-mine/
  apps/
    web/                            # 기존 게임 웹 (+ 신고 버튼·공지 배너·제재/스위치 안내)
    admin-web/                      # 신규: 운영자 SPA (Preact+Vite, SW/PWA·광고·외부 분석 없음)
      index.html
      vite.config.ts
      src/
        main.tsx                    # composition root, 포트 구현 주입
        App.tsx                     # 세션 상태와 화면·역할 연결
        routes.ts                   # 메뉴·주소·필요한 권한. 만든 화면만 넣는다
        pages/                      # Login, Me, Operators, Audit (이후 단계에서 Dashboard, Users …)
        ui/{atoms,molecules,organisms,templates}/
        services/                   # AdminApi(HTTP), SessionStore, Passkeys(WebAuthn), Navigation, Clock
        locales/{ko,en}.json        # 운영 UI는 ko 기본, en 보조
      test/
  crates/
    core/ protocol/ wasm/           # 기존. admin-server는 core에 의존하지 않음
    server/
      src/operations/               # 신규: ops listener·명령 처리·SanctionGate·AdmissionGate·공지/스위치
      src/reports/                  # 신규: 플레이어 신고 공개 API
    ops-protocol/                   # 신규: 내부 ops API 계약, OpsCommand, Role, required_role, 사유 코드
    admin-protocol/                 # 신규: 운영자 HTTP DTO → ts-rs → packages/admin-protocol
    admin-server/                   # 신규: 운영자 API 바이너리
      src/
        main.rs                     # composition root
        domain/                     # Operator, Role, Permission, OperatorSession, AuditEvent
        application/                # AuthService, InvitationService, LookupService, CommandService, AuditService
        ports/                      # OperatorStore, AuditStore, ReadModel, GameOpsPort, OidcVerifier,
                                    # PasskeyVerifier, Clock, IdGenerator
        infra/                      # pg_operator_store, pg_read_model, game_ops_http, webauthn
        http/                       # axum router, Origin/CSRF, 세션 extractor, 역할 guard, rate limit
        bin/bootstrap_owner.rs      # 최초 owner 초대 코드 발급 CLI (호스트 전용)
      tests/
  packages/
    design-tokens/                  # 공유. 운영 테마 변수(경고색 accent·환경 배지) 추가
    protocol/ core-bridge/          # 기존. admin-web은 사용하지 않음
    admin-protocol/                 # 신규: 생성 TS, 직접 수정 금지
  migrations/                       # 단일 forward 체인에 운영 migration 추가
  deploy/
    compose.yml                     # 기존 게임 스택 + 운영자 전용 DB 망, P2부터 ops 망·server 내부 listener
    admin/                          # 신규
      admin.compose.yml             # tailscale · admin-web · admin-server
      Dockerfile                    # admin-server·admin-web 이미지. 전용 .dockerignore로 게임 소스와 분리
      admin-nginx.conf              # 정적 화면·API 프록시·CSP 원본
      setup-db.sh                   # 운영자 DB 계정 생성·권한 부여 (호스트가 직접 실행)
      admin-grants.sql              # liar_admin_auth · liar_admin_read 권한
      tailscale-serve.json
      tailscale-acl.example.hujson
    tests/                          # 망·DB 역할 거부 검사 추가
  tests/e2e/admin/                  # 운영자 Playwright (가상 authenticator·게임 서버 대역)
  docs/workflow/operator-console.md # 구현 시 작성: tailnet·owner bootstrap·키 회전 runbook
```

```mermaid
flowchart LR
    OpsProto["crates/ops-protocol"] --> Server["crates/server"]
    OpsProto --> AdminServer["crates/admin-server"]
    OpsProto --> AdminProto["crates/admin-protocol"]
    AdminProto --> AdminServer
    AdminProto -->|"ts-rs 생성"| AdminTs["packages/admin-protocol"]
    AdminTs --> AdminWeb["apps/admin-web"]
    Tokens["packages/design-tokens"] --> AdminWeb
    Tokens --> Web["apps/web"]
    Core["crates/core"] --> Server
    PublicProto["crates/protocol"] --> Server
    PublicProto -->|"ts-rs 생성"| PublicTs["packages/protocol"] --> Web
```

의존 규칙(구현 시 CI 검사로 강제):

- `admin-server`는 `core`·`server`·공개 `protocol`에 의존하지 않는다. seed 생성·판정 코드를 운영자 프로세스에 싣지 않는다.
- 공개 `apps/web`은 `admin-protocol`을 import하지 않고, 공개 빌드 산출물에 운영자 라우트·DTO 문자열이 없어야 한다.
- 권한 판단 `required_role(command)`과 사유 코드는 `ops-protocol` 한 곳에만 둔다. admin-server의 사전 검사와 게임 서버의 방어 검사가 같은 함수를 쓴다.
- UI atom은 v1에서 디자인 토큰만 공유한다. 두 앱이 같은 atom을 필요로 할 때 `packages/ui-kit`으로 옮기는 것을 별도로 결정한다.

## 화면 구성

```mermaid
flowchart TD
    Login["로그인 · 패스키"] --> Dash["대시보드"]
    Dash --> Users["이용자 검색"]
    Users --> UserDetail["이용자 상세 · 제재 이력 · 최근 전적 · 신고"]
    UserDetail --> SanctionDlg["제재 대화상자 · 사유 · 기간 · 재인증"]
    Dash --> Live["실시간 방·매치"]
    Live --> MatchDetail["매치 상세 · 결과 요약"]
    Dash --> Reports["신고 큐"]
    Reports --> UserDetail
    Dash --> Daily["데일리·순위 관리"]
    Dash --> Notices["공지"]
    Dash --> Maint["점검"]
    Dash --> Switches["기능 스위치"]
    Dash --> Jobs["백업·복구·작업 현황"]
    Dash --> Audit["감사 로그"]
    Dash --> Operators["운영자 관리 · 초대 · 역할"]
    Dash --> Me["내 계정 · 패스키 · 세션"]
```

| 화면 | 주요 내용 | 데이터 출처 |
|---|---|---|
| 대시보드 | readiness, 입장 상태(open/paused/draining), 활성 매치(1:1/다인)·연결 수·대기열·방(대기/진행), 보드 풀, 점검·스위치 요약, 24시간 완료/중단 매치·신규 계정, NSM/D7과 완결성, 최근 백업·원장·정리 작업, 격리 상태 | ops listener 실시간 snapshot(관측 시각 표시) + `ops_read` view |
| 이용자 검색 | 내부 계정 ID 정확 일치, 닉네임 접두(2자 이상·NFC·대소문자 무시), 매치 ID. 20개씩 cursor | `ops_read.account_lookup` |
| 이용자 상세 | 닉네임·계정 ID·가입일/최근 접속일(일 단위)·온보딩 완료, 활성 제재와 1년 이력, 90일 신고 받은/보낸 건수, 90일 최근 매치 20개, 공식 데일리 완료와 무효화 상태 | view |
| 매치 상세 | 모드·규칙 버전/hash·시작/종료·종료 사유, 참가자(좌석·현재 닉네임 또는 삭제됨/봇·결과·열린 안전칸·순위) | view (seed 컬럼 없음) |
| 실시간 방·매치 | 방: ID·공개 여부·이름·정원/인원·상태·방장 닉네임. 매치: ID·모드·경과·참가자 닉네임·진행률·연결 상태 | ops listener (보드·게이지·lie·초대 코드 없음) |
| 신고 큐 | 미처리 우선, 사유 코드·신고 당시 표시 문자열·맥락(매치/방)·누적 건수, 처리(기각/제재 연결) | view + 명령 |
| 데일리·순위 | 오늘의 데일리 ID·완료 수·검증 시간 순위, 기록 무효화/복원 | view + 명령 |
| 공지 | 초안 작성(8언어, en 필수)·미리보기·예약·게시·철회 | view + 명령 |
| 점검 | 예약(시작/종료·사전 공지 연결)·지금 종료·취소, 현재 입장 상태 | view + 명령 |
| 기능 스위치 | 키별 상태·마지막 변경자/사유/시각, 변경(owner·재인증) | view + 명령 |
| 작업 현황 | 백업/원장/보존 정리/집계 작업의 최근 성공·실패 시각과 결과 코드 | `ops_read.job_runs` |
| 감사 로그 | 기간·운영자·동작·결과 필터. owner는 전체, moderator는 본인 것만 | `ops_admin.operator_audit_events` |
| 운영자 관리 | 운영자 목록·역할 변경·비활성화·초대 코드 발급(1회 표시) | `ops_admin` |
| 내 계정 | 패스키 추가/삭제(마지막 1개 삭제 금지), 내 세션 목록·철회 | `ops_admin` |

UI 원칙: 모든 화면 상단에 환경 배지(production/staging)와 운영 테마 색을 표시해 게임 화면과 혼동하지 않는다. 위험 명령은 대상 닉네임과 ID를 요약한 확인 대화상자를 거친다. 영구 제재는 대상 닉네임을, 무효 종료는 매치 ID 끝 6자리를 다시 입력해야 한다([위험 명령의 재입력 확인](#위험-명령의-재입력-확인)). 조회 결과는 "자료 없음"과 0을 구분하고 실시간 자료는 관측 시각과 30초 이상 지연을 표시한다. 키보드 조작과 화면 낭독기용 텍스트 상태를 제공한다(NFR06).

### 화면 공통 규칙

- 디자인 원본은 저장소에 올리지 않는 `admin_design/`이다. 색과 모서리 값은 `packages/design-tokens`의 `operator` 구역으로 옮겨 `operator.css`를 생성하고, 공개 게임은 이 파일을 불러오지 않는다. 원본의 채움 빨강(#E5484D)은 흰 글자 대비가 4.5:1에 못 미쳐 #C93A40을 쓴다.
- 메뉴에는 만든 화면만, 그 역할이 열 수 있는 것만 표시한다. 첫 화면은 대시보드다(#273 전까지는 "내 계정"). 권한이 없는 주소를 직접 열면 데이터를 요청하지 않고 권한 안내를 보여 준다.
- 화면은 60초마다, 그리고 탭으로 돌아올 때 세션을 백그라운드로 확인한다. 이 확인은 유휴 시간을 늘리지 않는다. 서버에 닿지 않으면 마지막 상태임을 표시하고, 401이면 로그인 화면으로 돌아가 세션이 끝났음을 알린다. 남은 시간은 서버 시각을 기준으로 계산한다.
- 재인증이 필요한 변경은 한 대화상자 안에서 대상 요약 → 패스키 재인증 → 실행 순서로 한다. 화면이 유효하다고 보더라도 서버가 428을 주면 다시 재인증을 요구한다. 변경이 거절되면 목록을 새로 읽어 최신 revision으로 다시 시도하게 한다.
- 초당 조회 상한(429)에 걸린 조회와 패스키 단계만 1.1초 뒤 한 번 다시 보낸다. 상한은 요청을 처리하기 전에 판정하므로 안전하다. 변경 명령은 다시 보내지 않는다.
- 초대 코드는 만든 직후 한 번만 보여 주고 브라우저 저장소·주소에 남기지 않는다. 브라우저 저장소에는 언어 선택만 둔다.
- `yarn test:e2e:admin`은 빌드한 화면을 HTTPS와 엄격 CSP로 제공하고 실제 운영자 API·PostgreSQL·가상 패스키로 확인한다. 게임 서버만 로컬 대역을 쓴다. `scripts/check-operator-separation.mjs`가 공개 게임과 운영자 산출물에 서로의 코드가 없는지 검사한다.

## 역할과 권한

| 동작 | viewer | moderator | owner |
|---|---|---|---|
| 대시보드·통계·작업 현황·실시간 방/매치·이용자/매치/데일리 조회 | O | O | O |
| 신고 큐 조회 | O | O | O |
| 신고 처리(기각/제재 연결) | - | O | O |
| 닉네임 초기화, 정지 1/3/7/30일, 기간 순위 제외 | - | O | O |
| 영구 정지·영구 순위 제외 | - | - | O (재인증) |
| 기간 제재 해제 | - | O | O |
| 영구 제재 해제 | - | - | O (재인증) |
| 데일리 기록 무효화·복원 | - | O | O |
| 대기 방 강제 종료·방 이름 초기화 | - | O | O |
| 진행 매치 무효 종료 | - | - | O (재인증) |
| 공지 작성·게시·철회 | - | O | O |
| 점검 예약·취소·즉시 종료 | - | - | O (재인증) |
| 기능 스위치 변경 | - | - | O (재인증) |
| 감사 로그 | - | 본인 기록 | 전체 |
| 운영자 초대·역할 변경·비활성화 | - | - | O (재인증) |
| 내 세션 조회·철회, 내 패스키 조회 | O | O | O |
| 내 패스키 추가·삭제 | O (재인증) | O (재인증) | O (재인증) |

- 권한은 모든 요청에서 서버가 현재 DB의 운영자 역할로 판정한다. 화면에서 버튼을 숨기는 것은 편의일 뿐 보안 경계가 아니다.
- "재인증"은 최근 5분 안의 패스키 assertion을 뜻한다. 세션 생성 시점의 인증으로 대신하지 않는다.
- 활성 owner가 1명일 때 그 owner의 강등·비활성화를 거절한다. 운영자는 자기 역할을 바꿀 수 없다.
- 운영자별 상한: 조회 초당 5회, 변경 명령 시간당 30회. 일괄(bulk) 명령은 v1에 두지 않는다.

## 요청 처리 파이프라인

```mermaid
flowchart TD
    Req["운영자 요청"] --> Net{"tailnet ACL 허용 기기인가"}
    Net -->|"아니오"| DropNet["연결 불가 · 서비스 응답 없음"]
    Net -->|"예"| Origin{"Origin이 운영 origin이고 CSRF 헤더가 있는가"}
    Origin -->|"아니오"| R403a["403 · 감사 기록"]
    Origin -->|"예"| Sess{"유효한 운영자 세션인가 · 만료 철회 비활성 확인"}
    Sess -->|"아니오"| R401["401 · 로그인으로"]
    Sess -->|"예"| Rate{"운영자별 상한 안인가"}
    Rate -->|"아니오"| R429["429 · 감사 기록"]
    Rate -->|"예"| Role{"required_role 충족하는가"}
    Role -->|"아니오"| R403b["403 · 감사 기록"]
    Role -->|"예"| Reauth{"재인증이 필요한 동작인가"}
    Reauth -->|"필요하고 5분 초과"| R428["재인증 요구 · 패스키"]
    Reauth -->|"불필요 또는 충족"| Quar{"이용자 데이터 조회이고 복구 격리 중인가"}
    Quar -->|"예"| R503["거절 · 격리 상태만 표시"]
    Quar -->|"아니오"| Kind{"조회인가 명령인가"}
    Kind -->|"조회"| Read["ops_read view 또는 ops listener 조회 · 조회 감사"]
    Kind -->|"명령"| Cmd["감사 requested 기록 후 서명된 ops 명령 전송"]
    Cmd --> Out["결과 감사 기록 · 응답"]
```

- 감사 `requested` 기록이 실패하면 명령을 보내지 않는다(fail-closed).
- 이용자 상세·검색처럼 개인과 연결된 조회는 감사한다. 대시보드 집계·작업 현황처럼 개인과 무관한 조회는 감사하지 않는다.

## 운영자 인증

[ADR0114](../adr/0114-operator-passkey-only-sign-in.md)에 따라 운영자 콘솔은 외부 신원 제공자 없이 Tailscale 사설망과 패스키만 쓴다(2026-12-27 사용자 지시, #321 설계·#322 구현). 운영자 계정은 `ops_admin.operators`에 있고, 서버가 운영자에 대해 저장하는 것은 표시 이름·역할·상태와 패스키 공개키뿐이다.

### 최초 owner와 운영자 초대

웹에는 최초 owner를 만드는 경로가 없다. 호스트 관리자가 CLI로 1회용 owner 초대 코드를 만든다. 이후 운영자는 owner가 콘솔에서 초대한다.

```mermaid
sequenceDiagram
    autonumber
    actor Host as 호스트 관리자
    participant CLI as bootstrap_owner CLI
    actor Op as 새 운영자
    participant Web as admin-web
    participant Api as admin-server
    participant DB as ops_admin
    Host->>CLI: docker compose run bootstrap-owner
    CLI->>DB: 활성 owner가 없을 때만 owner 초대 생성 · 30분 · code hash 저장
    CLI-->>Host: 초대 코드 1회 출력
    Note over Host,Op: 이후 운영자는 owner가 콘솔에서 역할을 지정해 초대 · 24시간
    Op->>Web: 초대 코드 입력
    Web->>Api: POST /auth/invitations/redeem
    Api->>DB: code hash 조회 · 미사용 미만료 확인 · 등록 거래 생성 · 5분
    Api-->>Web: 204 · 흐름 쿠키
    Op->>Web: 표시 이름 · 기기 이름
    Web->>Api: POST /auth/passkey/register/options
    Api-->>Web: 등록 challenge · residentKey required · userVerification required
    Web->>Op: 기기 생체인증 또는 PIN
    Web->>Api: 등록 응답
    Api->>DB: 한 transaction으로 operator · passkey 생성 · 초대 소비 · 세션
    Api->>DB: 감사 operator.enrolled
    Api-->>Web: 세션 쿠키 발급
```

- **초대 코드 확인**: 쓸 수 없는 코드는 400 `invitation_invalid`다. 확인 요청도 로그인 상한에 든다. 코드가 맞으면 등록 거래만 만들고 운영자는 아직 만들지 않는다. 패스키 등록을 마칠 때 초대를 다시 확인하고 소비한다.
- **패스키 저장 요구**: 사용자 이름 없이 로그인하려면 authenticator가 credential을 저장해야 하므로 등록 옵션은 `residentKey: required`다. 휴대폰·PC의 플랫폼 패스키는 저장한다. 저장하지 못하는 보안 키는 등록이 실패하고 화면이 다른 기기를 쓰라고 안내한다.
- **user handle**: 새 운영자의 ID는 등록 거래의 ID이고, authenticator는 이 ID를 user handle로 저장한다. 로그인할 때 이 값으로 운영자를 찾는다.

**비활성 운영자의 복귀 ([#319](https://github.com/crystal23733/search-mine/issues/319), [#322](https://github.com/crystal23733/search-mine/issues/322)).** 운영자는 지우지 않고 비활성화한다. 실수로 비활성화했거나 패스키를 모두 잃은 운영자는 owner가 운영자 관리의 비활성 행에서 만든 **복귀 초대**로 같은 운영자 기록에 돌아온다. "다시 켜기" 버튼은 두지 않는다. 버튼으로 되살리면 비활성화의 이유였을 수 있는 예전 패스키(잃어버린 기기)가 다시 통하기 때문이다.

- **판정**: 외부 신원이 없으므로 서버는 같은 사람을 알아보지 않는다. 초대에 돌아올 운영자가 정해져 있으면 복귀, 없으면 새 운영자다. 사람은 초대한 owner가 확인한다.
- **복귀 초대 발급**: `POST /operators/invitations`에 역할과 함께 `returning_operator_id`를 보낸다. 일반 초대와 같이 owner·5분 재인증이 필요하다. 대상이 지금 비활성이 아니면 409 `conflict`다. 감사는 `operator.invited`이고 대상은 돌아올 운영자, detail은 역할이다(일반 초대의 대상은 초대다).
- **복귀 등록**: 한 transaction에서 대상 운영자가 아직 비활성인지 다시 확인한다. 그 사이 상태가 바뀌었으면 `invitation_invalid`로 거절하고 아무것도 바꾸지 않는다(초대도 소비하지 않는다). 그다음 같은 운영자 ID를 초대 역할의 `active`로 바꾸고(`disabled_at` 비움, revision 증가), 표시 이름을 새로 입력한 값으로 바꾸고, 예전 패스키를 모두 지우고 새 패스키 하나만 넣는다. 초대를 소비하고 세션을 발급한다. 감사는 `operator.reactivated`(대상 운영자, 초대, 역할)다. 새 패스키의 user handle은 원래 운영자 ID다.
- **화면**: 등록 화면은 새 운영자와 같다. 운영자 관리의 비활성 행에는 owner에게 "복귀 초대" 버튼이 있고, 만든 코드는 일반 초대처럼 한 번만 보인다. 다른 역할에게는 "owner가 복귀 초대를 보내면 이 기록으로 돌아옵니다"를 보인다. 비활성화 확인창은 되돌리는 방법이 복귀 초대라고 알린다.
- **DB 권한**: `liar_admin_auth`는 `ops_admin.operators(display_name)` UPDATE를 가진다(#319).

### 로그인과 세션

```mermaid
sequenceDiagram
    autonumber
    actor Op as 운영자
    participant Web as admin-web
    participant Api as admin-server
    participant DB as ops_admin
    Op->>Web: 운영 URL 접속 · tailnet 경유
    Web->>Api: GET /session
    Api-->>Web: 401
    Op->>Web: 패스키로 로그인
    Web->>Api: POST /auth/passkey/assert/options
    Api->>DB: 로그인 거래 저장 · 5분 · 흐름 쿠키의 hash와 challenge 상태
    Api-->>Web: 허용 목록이 빈 challenge · 흐름 쿠키
    Web->>Op: 이 기기에 저장된 패스키 선택 · 생체인증 또는 PIN
    Web->>Api: assertion · user handle 포함
    Api->>DB: challenge 상태를 한 번만 꺼냄 · user handle과 credential ID로 패스키 조회
    alt 패스키 없음 · 서명 실패 · 운영자 비활성
        Api->>DB: 감사 login.denied
        Api-->>Web: 같은 형태의 거절 passkey_rejected
    else 활성 운영자의 패스키
        Api->>DB: 서명 · sign count 검증 · 세션 생성 · 감사 login.succeeded
        Api-->>Web: __Host- 쿠키 · Secure HttpOnly SameSite Strict
    end
```

| 항목 | 값 |
|---|---|
| 로그인 흐름 묶음 | 등록·로그인을 시작할 때 만든 256-bit 난수를 `__Host-` 흐름 쿠키(Secure·HttpOnly·SameSite Strict, 5분)로만 준다. DB에는 hash만 저장한다. DB나 백업이 유출돼도 진행 중인 로그인을 이어받을 수 없고, 다른 브라우저의 응답은 거절된다 |
| 사용자 이름 없는 로그인 | challenge의 허용 목록은 비어 있고 브라우저가 이 origin에 저장된 패스키를 고른다. 서버는 응답의 user handle(운영자 ID)과 credential ID가 함께 맞는 패스키 하나만 검증에 쓴다 |
| 거절 | 모르는 패스키·다른 운영자의 credential·비활성 운영자·서명 실패는 모두 403 `passkey_rejected`와 감사 `login.denied`(`passkey_rejected`)다. 감사의 운영자 ID는 저장된 패스키가 실제로 맞은 경우에만 남긴다. 브라우저가 보낸 user handle을 그대로 옮기지 않는다 |
| 패스키 | WebAuthn, userVerification required, 운영 origin을 RP ID로 사용. 운영자당 최대 5개 |
| 세션 | 원문 토큰 미저장(hash만), 유휴 30분·절대 12시간, 로그아웃·비활성화·역할 변경 시 즉시 철회 |
| 유휴 판정 | 운영자가 직접 한 요청만 유휴 시간을 늘린다. 화면의 자동 새로고침은 `X-Liar-Admin-Background`를 보내고 연장하지 않는다 |
| 재인증 | 민감 동작 전 5분 이내 패스키 assertion. 로그인 때의 패스키 확인은 재인증으로 치지 않는다 |
| 초대 유효 조건 | 미사용·미만료이고, 발급한 owner가 아직 활성 owner일 것. bootstrap 초대는 활성 owner가 없을 때만 소비할 수 있고 새로 발급하면 이전 것은 무효. 복귀 초대는 대상 운영자가 비활성일 때만 소비된다 |
| CSRF | Origin 정확 일치 + 사용자 정의 헤더 + SameSite Strict. 다른 사이트에서 돌아오는 요청이 없으므로 모든 인증 경로가 이 검사를 받는다 |
| 실패 상한 | 출발 주소별 10분 10회의 로그인·초대 확인 시작 제한(메모리, 주소 미저장) |

## 운영 명령과 내부 ops API

게임 서버는 공개 리스너와 별도로 **ops 망에만 bind하는 내부 listener**를 연다. 공개 nginx에는 이 경로가 없다.

| 경로 | 용도 | 최소 역할 |
|---|---|---|
| `GET /ops/v1/live` | 실시간 snapshot: readiness·입장 상태·활성 매치/연결/대기열/방·보드 풀·관측 시각 | viewer |
| `GET /ops/v1/rooms?cursor=` | 방 목록(비공개 포함, 초대 코드 제외) | viewer |
| `GET /ops/v1/matches/live?cursor=` | 진행 매치 요약(보드·게이지·lie 제외) | viewer |
| `POST /ops/v1/commands` | `OpsCommand` 1건 실행 | 명령별 `required_role` |
| `GET /ops/v1/commands/{command_key}` | 명령 receipt 재조회(감사 보정용) | viewer |

**요청 envelope**: `{command_key, request_id, actor: {operator_id, role}, issued_at, command}`. admin-server가 파일 secret 키로 HMAC-SHA256 서명해 `X-Ops-Signature`에 싣는다. 게임 서버는 서명, `issued_at` ±30초, `required_role(command) ≤ actor.role`, 크기 상한 8KiB(명령은 16KiB), 동시 처리 상한을 확인한다. 망 격리와 서명을 둘 다 통과해야 한다. 키는 회전 기간 동안 두 버전을 허용한다.

**멱등성**: `command_key`(UUID)를 `ops_command_receipts`에 명령 효과와 같은 transaction으로 기록한다. 같은 키의 재시도는 원래 결과를 반환하고, 같은 키에 다른 내용이 오면 거절한다. receipt는 7일 보관한다.

| OpsCommand | 효과 | 최소 역할 |
|---|---|---|
| `AccountResetNickname` | 닉네임 NULL → 다음 요청에서 기존 온보딩으로 새 닉네임 설정 | moderator |
| `AccountSuspend{days: 1/3/7/30}` / `{permanent}` | 온라인·공식 데일리·신고 제출 차단, 대기열/대기 방에서 즉시 제거 | moderator / owner |
| `AccountExcludeRanking{days}` / `{permanent}` | 공개 데일리 순위에서 제외 | moderator / owner |
| `SanctionLift{sanction_id}` | 제재 해제(영구는 owner) | moderator |
| `DailyInvalidate{completion_id}` / `DailyRestore` | 공개 순위에서 기록 제외/복원 | moderator |
| `ReportResolve{report_id, dismiss 또는 sanction_id}` | 신고 처리 | moderator |
| `RoomClose{room_id}` / `RoomResetName{room_id}` | 대기 방 종료 / 기본 이름으로 교체 | moderator |
| `MatchVoid{match_id}` | 기존 서버 장애 abort와 같은, 승패·순위 없는 무효 종료 | owner |
| `NoticePublish` / `NoticeWithdraw` | 공지 게시/철회 | moderator |
| `MaintenanceSchedule` / `MaintenanceCancel` / `MaintenanceEndNow` | 점검 예약/취소/즉시 종료 | owner |
| `SwitchSet{key, enabled}` | 기능 스위치 변경(revision CAS) | owner |

모든 명령은 사유 코드가 필수다. 자유 텍스트 메모는 운영 감사에만 남기고(최대 200자, 이용자에게 비공개), 이용자에게는 사유 코드의 8언어 번역만 보인다.

**명령 경로 계약 ([#285](https://github.com/crystal23733/search-mine/issues/285), P3-1).** 제재·기록 관리 명령 여섯 개를 먼저 연다. 신고·방·매치·공지·점검·스위치 명령은 P4·P5에서 같은 경로에 더한다.

- **켜기**: `LIAR_OPS_COMMANDS=enabled`일 때만 `POST /ops/v1/commands`와 `GET /ops/v1/commands/{command_key}`가 있다. 그 밖에는 두 경로 모두 404다. 운영 compose 기본값은 꺼짐이고, 8언어 정책 문서에 제재 처리를 반영한 뒤 운영자가 환경파일에서 켠다(#288).
- **본문**: `{command_key, actor: {operator_id, role}, command}`. 서명·시각·동시 처리 상한은 조회와 같다. 본문 상한은 16KiB다(#298). `command`는 `kind`로 구분한다.

| `kind` | 필드 | 최소 역할 |
|---|---|---|
| `account_reset_nickname` | `account_id`, `reason` | moderator |
| `account_suspend` | `account_id`, `duration`, `reason` | moderator, `permanent`는 owner |
| `account_exclude_ranking` | `account_id`, `duration`, `reason` | moderator, `permanent`는 owner |
| `sanction_lift` | `sanction_id`, `reason` | moderator. 영구 제재는 대상 행을 읽은 뒤 owner만 |
| `daily_invalidate` | `completion_id`, `reason` | moderator |
| `daily_restore` | `completion_id`, `reason` | moderator |

- **기간과 사유 코드**: `duration`은 `1d`·`3d`·`7d`·`30d`·`permanent`. 조치 사유는 `offensive_nickname`·`offensive_room_name`·`abusive_play`·`cheating_suspected`, 되돌림(해제·복원) 사유는 `issued_in_error`·`appeal_accepted`·`early_release`다. 메모는 게임 서버로 보내지 않는다.
- **처리 순서**: 한 transaction에서 receipt 조회 → 대상 잠금(`FOR UPDATE`) → 효과 → receipt 기록. 같은 키의 receipt가 있으면 digest(운영자 ID와 `command`의 SHA-256)를 비교해 같으면 저장된 결과를, 다르면 409 `command_key_reused`를 돌려준다. 같은 키가 동시에 오면 늦은 쪽은 receipt 충돌로 되돌린 뒤 저장된 결과를 다시 읽는다.
- **결과**: `applied`(효과 있음. `result_ref`는 제재 ID 또는 완료 기록 ID), `unchanged`(이미 그 상태: 닉네임 없음, 이미 해제·만료된 제재, 이미 무효·복원된 기록), `not_found`. 셋 다 receipt로 남아 같은 키는 언제나 같은 결과다. 역할이 모자라면 403 `forbidden`이고 receipt를 남기지 않는다.
- **효과**: 닉네임 초기화는 `auth_accounts.nickname`을 비우고 이력용 `nickname_reset` 행(시작=끝=실행 시각)을 남긴다. 기존 로그인 흐름이 다음 요청부터 온보딩으로 보낸다. 정지와 닉네임 초기화는 처음 적용될 때 커밋 뒤 한 번, 빠른 대전 대기열·1:1 코드 방(시작 예약 포함)·라운드 시작 전 다인 방(대기·준비·카운트다운)에서 계정을 뺀다. 이용자가 직접 취소하거나 방을 나간 것과 같다. 진행 중이거나 결과를 보는 방과 진행 매치는 그대로다. 같은 키를 다시 보내면 receipt만 돌려준다. 진입 거절(`SanctionGate`)과 공개 순위 제외는 #286이다.
- **보존**: receipt는 7일, 제재는 끝난 시각(만료·해제·초기화) 뒤 1년이다. 정리 작업(`retention`)의 `command_retention` 단계가 다른 보존 단계와 같은 주기·상한으로 지운다. 영구 제재는 해제되기 전까지 남는다. 무효화 행은 원본 완료 기록이 지워질 때 함께 지워진다.
- **DB 권한**: `liar_app`은 `account_sanctions`에 SELECT·INSERT·DELETE와 해제 열(`lifted_at`, `lifted_by_operator`, `lift_reason_code`) UPDATE, `daily_completion_invalidations`에 SELECT·INSERT·UPDATE·DELETE, `ops_command_receipts`에 SELECT·INSERT·DELETE만 가진다.

### 제재 명령 시퀀스

```mermaid
sequenceDiagram
    autonumber
    actor Mod as moderator
    participant Web as admin-web
    participant Api as admin-server
    participant Audit as ops_admin 감사
    participant Ops as 게임 ops listener
    participant Svc as OperationsService
    participant PG as 게임 DB
    participant Mem as 로비 방 레지스트리
    Mod->>Web: 이용자 상세에서 7일 정지 · 사유 코드
    Web->>Api: POST /commands · Idempotency-Key
    Api->>Api: 세션 · 역할 · 상한 확인
    Api->>Audit: requested 기록
    Api->>Ops: 서명 envelope · AccountSuspend
    Ops->>Ops: 서명 · 시각 · required_role 검증
    Ops->>Svc: 명령 전달
    Svc->>PG: BEGIN · receipt 확인 · 계정 잠금 · 제재 삽입 · receipt 기록 · COMMIT
    alt 이미 처리된 command_key
        PG-->>Svc: 기존 receipt
    end
    Svc->>Mem: 대기열과 대기 방에서 제거 · 진행 판은 유지
    Svc-->>Ops: 결과 · sanction_id
    Ops-->>Api: 200 receipt
    Api->>Audit: succeeded 기록
    Api-->>Web: 결과 표시
    Note over Api,Audit: succeeded 기록 실패 시 시작 때 receipt를 재조회해 감사 보정
```

**콘솔 명령 계약 ([#287](https://github.com/crystal23733/search-mine/issues/287), P3-3).** 운영자 화면은 `POST /api/commands` 하나로 위 명령 여섯 개를 보낸다.

- **본문**: `{command_key, command, memo, confirmation}`. `command`는 ops 명령과 같은 JSON이고 admin-server가 `OpsCommand`로 엄격하게 읽는다(모르는 필드 거절). 화면용 TS 타입은 `admin-protocol`의 `ConsoleCommand`이며 시험이 두 형식의 JSON이 같음을 확인한다. `command_key`는 대화상자가 만든다. 명령과 재입력 값이 같으면 같은 키를 다시 쓰고, 둘 중 하나가 바뀌면 새 키를 만든다. 메모는 명령이 아니므로 바꿔도 키가 그대로다. 대화상자를 닫으면 키를 버린다. 화면과 HTTP 클라이언트는 명령을 자동으로 다시 보내지 않는다(요청 상한 응답에도 다시 보내지 않는다).
- **권한**: `issue_sanctions`(moderator)는 닉네임 초기화, 기간 정지·순위 제외, 기간 제재 해제, 데일리 무효화·복원이다. `issue_permanent_sanctions`(owner, 재인증)는 영구 정지·영구 순위 제외와 영구 제재 해제다. 해제는 대상 제재를 조회 view에서 읽어 영구인지 판단한다. 게임 서버도 `required_role`로 다시 확인한다.
- **처리 순서**: 세션·명령 상한(시간당 30회)·`issue_sanctions` → 본문 검사(빈 키·메모, 400) → 복구 격리(423) → 대상 확인(영구 명령은 계정, 해제는 제재. 없으면 404) → 영구면 owner·재인증(403·428) → 재입력 비교 → 감사 `requested` → 서명한 명령 전송 → 결과 감사 → 응답. 감사 `requested`를 쓰지 못하면 보내지 않는다.
- **재입력**: 영구 정지·영구 순위 제외만 받는다. 대상의 현재 닉네임과 NFC·앞뒤 공백 제거·대소문자 무시로 비교하고, 닉네임이 없으면 계정 ID 끝 6자리와 대소문자 무시로 비교한다. 다르면 400 `confirmation_mismatch`와 감사 `denied`(`confirmation_mismatch`)를 남기고 게임 서버로 보내지 않는다. 이 거절 행에는 `command_key`를 두지 않는다. 보내지 않은 명령이고, 키가 있으면 나중에 같은 키로 보낸 명령의 결과 행으로 읽혀 감사 보정에서 빠지기 때문이다. 다른 명령에 재입력 값이 오면 400 `invalid`다.
- **메모**: 선택이다. 앞뒤 공백을 지우고 NFC로 맞춘 뒤 200 grapheme 이하이며 숨은 문자를 거절한다. 감사 `requested` 행의 detail에만 남고 게임 서버로 가지 않는다.
- **감사**: 동작은 `sanction.nickname_reset`·`sanction.suspend`·`sanction.exclude_ranking`·`sanction.lift`·`daily.invalidate`·`daily.restore`다. 대상은 계정·제재·데일리 기록 ID, `reason_code`는 명령의 사유 코드, `command_key` 열에 키를 둔다. detail은 `requested`에 기간·메모, `succeeded`에 결과·`result_ref`만 둔다.
- **결과 대응**:

| 게임 서버 응답 | 결과 감사 | 콘솔 응답 |
|---|---|---|
| 200 receipt | `succeeded` | 200 `{result, result_ref}` (`applied`·`unchanged`·`not_found`) |
| 403 | `denied` `role_required` | 403 `forbidden` |
| 409 | `failed` `command_key_reused` | 409 `conflict` |
| 400·401·404(명령 경로 꺼짐) | `failed` `commands_unavailable` | 503 `unavailable` |
| 응답 없음·5xx·잘못된 본문 | 쓰지 않음(적용 여부 모름) | 503 `live_unavailable`. 같은 키로 다시 보내면 저장된 결과를 받는다 |

- **감사 보정**: admin-server는 시작할 때 7일 안의 `requested` 가운데 같은 `command_key`의 결과 행이 없고 1분이 지난 것을 오래된 순으로 최대 100개 골라 receipt를 다시 읽는다. receipt가 있으면 `succeeded`, 404면 `failed`(`not_received`)를 원래 운영자·요청 ID로 남긴다. 그 밖의 응답이면 다음 시작 때 다시 한다. 결과 감사를 쓰지 못한 명령도 같은 방법으로 보정된다.
- **주간 감사 대조 ([#330](https://github.com/crystal23733/search-mine/issues/330), KR2·TS55①)**: 게임 서버가 처리한 명령마다 같은 `command_key`의 `succeeded` 감사가 있는지 대조한다.
  - 읽기 view `ops_read.command_receipts`: `command_key`, `command_kind`, `result_code`, 접수 시각(초)만 있다. 요청 digest·운영자 ID·`result_ref`는 대조에 필요 없어 넣지 않는다. 이용자 정보가 아니므로 복구 중에도 보인다.
  - 조회 `GET /api/audit/reconciliation`: 권한 `read_all_audit`(owner). 범위는 DB 시각 기준 receipt 보존 기간인 최근 7일이고, 접수된 지 1분이 안 된 receipt는 결과 감사를 쓰는 중일 수 있어 뺀다. 응답은 범위(시작·끝 시각), 범위 안 receipt 수, 같은 키의 `succeeded` 감사가 있는 receipt 수, 감사가 없는 receipt(오래된 순 최대 50개: 키·종류·접수 시각)다. 같은 키로 다시 보낸 명령은 receipt 하나·감사 성공 여러 행이어도 한 건이다. `requested`나 `failed`만 있는 receipt는 빠진 것으로 센다. 조회는 감사 로그 열람처럼 감사에 남기지 않는다.
  - 화면: 감사 로그(`/audit`) 머리 아래, `read_all_audit`가 있을 때만 "감사 대조 · 최근 7일" 카드를 보인다. "receipt N건 · 성공 감사 M건 · 비율"이고 빠짐이 없으면 정상 색, 있으면 위험 색과 표(종류·접수 시각·키)다. receipt가 없으면 100%가 아니라 "대조할 명령 없음"이다. "다시 대조" 버튼이 있다. 결과를 아직 쓰지 못한 명령은 콘솔 서버를 다시 시작하면 위 감사 보정이 채운다는 안내와, 그래도 남으면 개발 이슈로 남기라는 안내를 함께 둔다.
  - KR2 측정: owner가 매주 이 카드를 열어 100%인지 확인한다([운영 절차](../workflow/operator-console.md#8-매주-확인)).
- **조회 추가**: `ops_read.account_sanctions`는 끝난 지 1년 안의 제재(영구는 해제 전까지)를 보이고 격리 중에는 비어 있다. `ops_read.daily_records`에 복원되지 않은 무효화가 있는지(`invalidated`)를 더한다. 이용자 상세는 제재 이력(최신순, 상태 `active`·`ended`·`lifted`·`applied`, 발행·해제 운영자 이름)과 무효화된 기록 수를, 데일리 기록은 무효화 여부를 함께 준다.
- **화면**: 이용자 상세 머리에 닉네임 초기화·순위 제외·이용 정지(moderator 이상), 영구 정지(owner) 버튼을 두고, 계정 정보 위에 활성 제재 배지(없으면 "활성 제재 없음")를 둔다. 제재 이력 표는 종류·사유·기간·상태·발행자이고, 해제할 수 있는 활성 제재에만 해제 버튼이 있다(영구는 owner만). 오른쪽 공식 데일리 칸은 90일 완료 수·무효화된 기록 수·공개 순위 반영 여부다. 제재 대화상자는 조치 종류·기간(영구는 owner만, 아니면 잠김)·적용 효과·사유 코드·메모(남은 글자 수) 순서다. 기간 조치·해제·데일리 명령은 재인증 패널이 없다. 영구 조치는 위험 색 확인창에서 재인증과 재입력이 맞아야 실행 버튼이 켜지고, 영구 제재 해제는 재인증을 거친다. 데일리 기록 표에는 상태 열과 무효화·복원 버튼이 있고, 무효화된 기록은 표에 남되 순위 번호가 없다. 결과는 `applied`면 "적용했습니다", `unchanged`면 "이미 그 상태입니다", `not_found`면 "대상을 찾지 못했습니다"를 보이고 화면을 다시 읽는다. 거절되면 대화상자가 열린 채 이유를 보인다. 게임 서버 응답이 없으면 적용 여부를 모르니 그대로 다시 보내라고 안내하고, 404면 화면을 다시 읽는다. viewer에게는 버튼이 없다. 감사 로그는 명령의 사유 이름·기간·결과·메모를 함께 보인다. 이용자 문구 미리보기는 두지 않는다(아래 이용자 제한 안내 참고).

### 실시간 현황 조회

```mermaid
sequenceDiagram
    autonumber
    participant Web as admin-web 대시보드
    participant Api as admin-server
    participant Ops as 게임 ops listener
    participant View as ops_read view
    loop 10초마다
        Web->>Api: GET /dashboard
        par 실시간
            Api->>Ops: GET /ops/v1/live · 2초 제한
        and 집계
            Api->>View: 지표 · 작업 · 격리 상태
        end
        alt ops 응답 없음
            Api-->>Web: 실시간 unavailable · 마지막 관측 시각
        else 정상
            Api-->>Web: snapshot · observed_at
        end
    end
```

게임 서버가 응답하지 않아도 admin-server는 집계 화면을 계속 제공한다. admin-server가 멈춰도 게임 서버는 ops 요청이 오지 않을 뿐 영향받지 않는다.

#### 내부 listener 계약 (#272)

P2에서는 조회 경로 세 개만 연다. 명령 경로(`/ops/v1/commands`)는 P3에서 같은 서명 규칙 위에 더한다.

**서명.** admin-server가 요청마다 아래 다섯 헤더를 붙인다. 게임 서버는 모두 맞아야 처리한다. 키·검증 코드는 두 프로세스가 함께 쓰는 `liar-ops-protocol`에 한 번만 둔다.

| 헤더 | 값 |
|---|---|
| `x-ops-key` | 키 version(정수). 회전 중에는 두 version을 받는다 |
| `x-ops-issued-at` | 보낸 시각(유닉스 초). 게임 서버 시계와 ±30초 안 |
| `x-ops-request-id` | 소문자 UUID |
| `x-ops-signature` | 아래 문자열의 HMAC-SHA256, 소문자 hex 64자 |

서명 문자열은 `liar-ops/1`, 메서드, 경로와 query, `issued_at`, `request_id`, 키 version, 본문 SHA-256 hex를 줄바꿈으로 이은 것이다. 비교는 상수 시간으로 한다. 30초 안에 같은 조회를 다시 보내는 것은 결과가 같으므로 막지 않는다. 명령은 P3의 `command_key` receipt가 중복을 막는다.

**키 파일 `ops_keys`.** 기존 digest 키와 같은 `{"current":1,"keys":[{"version":1,"key":"<32바이트 base64url>"}]}` 형식이고 키는 1~2개다. 게임 서버와 admin-server가 같은 파일을 읽는다(둘 다 UID 10001). admin-server는 `current`로 서명하고 게임 서버는 목록의 모든 version을 받는다. 회전은 새 키 추가 → 두 서버 재시작 → `current` 변경 → 재시작 → 옛 키 삭제 순서다.

**상한.** 동시 처리 4개(넘으면 기다리지 않고 바로 503), 요청 2초, 본문 8KiB. 서명이 틀린 요청은 게임 상태를 건드리기 전에 401로 끝난다. 조회는 게임 서버 메모리의 잠금을 잠깐 잡아 숫자를 세거나 최대 50개를 복사할 뿐, 매치 actor의 우편함·DB를 거치지 않는다.

**주소.** 게임 서버는 `LIAR_OPS_BIND`(compose에서는 `ops-listener:3100`)에 bind한다. `ops-listener`는 `ops` 망에서만 쓰는 별칭이라 그 망의 주소 하나로만 풀리고, 공개 nginx가 있는 `app` 망 주소에는 아무것도 듣지 않는다. `LIAR_OPS_BIND`와 `LIAR_OPS_KEYS`는 둘 다 있거나 둘 다 없어야 하며, 없으면 내부 주소를 열지 않는다(로컬 개발).

| 경로 | 응답 |
|---|---|
| `GET /ops/v1/live` | `observed_at`(초), `ready`, `admission`(`open`/`draining`, P3에서 `paused` 추가), 진행 매치 수(1:1·봇·다인)와 준비 중인 다인 판 수, 사용 중 연결 수와 상한, 빠른 대전 대기 인원, 방 수(대기·진행)와 1:1 코드 방 수, 준비된 보드 수와 상한 |
| `GET /ops/v1/rooms?cursor=` | 방 ID 순 50개: ID·공개 여부·제목·정원·인원·단계·방장 닉네임. 비공개 방 포함, 초대 코드 없음 |
| `GET /ops/v1/matches/live?cursor=` | 매치 ID 순 50개: ID·종류(`duel`/`bot`/`race`)·경과 초·참가자 계정 ID(봇은 null)·안전 칸 총수·자리별 진행 |

**자리별 진행 ([#278](https://github.com/crystal23733/search-mine/issues/278)).** 운영자가 P3 무효 종료 전에 멈춘 판을 알아보도록 자리마다 연 안전 칸 수와 연결 상태(`connected`/`reconnecting`/`left`)를 보인다.

- 값은 상대가 이미 받는 것에서만 만든다. 1:1과 봇 판은 각 자리의 상대 화면에 있는 진행(연 안전 칸·재연결 대기 여부), 다인 판은 코어가 다른 자리에 보이는 진행과 포기 여부다. `left`는 다인 판에서 포기한 자리다. 재연결 남은 시간·기절·게이지·칸 위치·lie는 쓰지 않는다. 안전 칸 총수는 공개 규칙의 가로×세로−지뢰다.
- 매치 actor는 한 단계를 처리하고 화면 변경을 보낸 뒤 요약을 계산해, 직전에 쓴 값과 다를 때만 핸들의 공유 칸에 쓴다. 쓰기는 판정·저장·전송 뒤에 하고 기다리지 않으므로 처리 순서를 바꾸지 않는다. 핸들을 만들 때 첫 요약을 넣어 둔다.
- listener는 레지스트리 잠금 아래에서 핸들 참조만 복사하고, 잠금을 놓은 뒤 쪽에 든 최대 50개의 공유 칸만 읽는다. actor 우편함은 거치지 않는다.
- 두 필드는 없으면 기본값(총수 null, 자리 빈 목록)으로 읽는다. 게임 서버와 콘솔을 따로 배포해도 옛 쪽과 새 쪽이 서로 읽힌다.

**admin-server 쪽.**

| 경로 | 동작 |
|---|---|
| `GET /api/dashboard` | 기존 응답에 `live`를 더한다. 게임 서버가 2초 안에 답하면 `available`과 snapshot, 아니면 `unavailable`과 이 프로세스가 마지막으로 받은 `observed_at`(없으면 null). 옛 숫자는 보내지 않는다. 복구 중에도 열린다 |
| `GET /api/live/rooms?cursor=` | `read_operations`. 방 목록 그대로. 닉네임이 있으므로 복구 중에는 423 |
| `GET /api/live/matches?cursor=` | `read_operations`. 참가자 닉네임은 `ops_read.account_lookup`에서 한 번에 찾는다(삭제·없음은 null). 자리별 진행을 그대로 옮기되, 자리 수가 계정 수와 다르거나 총수 없이 진행이 오거나 연 칸이 총수를 넘으면 그 쪽 전체를 `live_unavailable`로 본다. 진행이 없으면 null. 복구 중에는 423 |

게임 서버가 답하지 않으면 두 목록은 503 `live_unavailable`이다. 응답은 256KiB까지만 읽고 redirect를 따라가지 않는다. 조회 기록은 감사하지 않는다(계정·매치 상세 열람만 감사). `LIAR_ADMIN_OPS_URL`과 `LIAR_ADMIN_OPS_KEYS`도 둘 다 있거나 둘 다 없어야 하고, 없으면 실시간 값은 항상 unavailable이다.

**망.** 게임 compose가 `ops` 망(internal)을 만들고 `server`만 별칭 `ops-listener`로 붙는다. 운영자 compose의 `admin-server`는 이 망을 외부 망(`<게임 프로젝트>_ops`)으로 쓴다. `admin_db`와 같은 방식이다. 같은 망에 있다고 게임 쪽이 운영 API에 닿으면 안 되므로 `admin-server`도 `LIAR_ADMIN_BIND=admin-api:3100`으로 `mgmt` 망 별칭 주소에만 bind하고, `admin-web`의 nginx는 `admin-api`로 연결한다. 배포 시험은 `ops` 망에서 3100이 게임 서버에만 열리고 콘솔 두 컨테이너에는 닫힌 것, 다른 망에서 게임 서버 3100이 닫힌 것을 컨테이너 주소로 확인한다.

## 기능별 설계

### 운영 조회 (FR20)

- 대시보드 실시간 값은 게임 서버 메모리에서 계산한 snapshot이며 관측 시각을 함께 보낸다. 자료가 없으면 0이 아니라 unavailable로 표시한다.
- 제품 통계는 기존 익명 NSM/D7 집계(ADR0067/0068)를 그대로 읽는다. 표본·기간·완결성·stale을 함께 표시하고 원시 이벤트를 운영자에게 열지 않는다.
- 이용자 조회는 [불변 조건](#보안개인정보공정성-불변-조건)의 최소 필드만 쓴다. 삭제된 계정은 행 자체가 없으므로 "없음"으로 보인다. 90일이 지난 결과는 기존 보존 정책대로 보이지 않는다.
- 복구 격리(`service_recovery_control`) 중에는 이용자와 연결된 조회를 모두 거절하고 격리 상태만 보여 준다. view 조건과 admin-server 검사 두 곳에서 막는다.
- 작업 현황은 백업·원장·보존 정리·집계 작업이 종료 때 `ops_job_runs`에 남긴 결과 코드만 읽는다. 파일 경로·키·용량 세부는 남기지 않는다.

**조회 API (#270, P2-1)** — 모두 `GET`, 조회 상한(초당 5회)을 쓴다.

| 경로 | 권한 | 격리 중 | 감사 |
|---|---|---|---|
| `/api/dashboard` | `read_operations` | 열림. 격리 상태와 익명 집계만, 최근 활동 수는 `null` | 없음 |
| `/api/search?q=&after=` | `read_players` | 423 `quarantined` | 없음 |
| `/api/accounts/{id}` | `read_players` | 423 | `account.viewed` |
| `/api/matches/{id}` | `read_players` | 423 | `match.viewed` |
| `/api/dailies`, `/api/dailies/{id}/records` | `read_players` | 423 | 없음 |

- 두 권한은 모두 viewer부터 쓸 수 있다. 권한 이름과 역할은 `ops-protocol`에 있다.
- 검색어가 UUID이면 그 ID의 계정과 매치를 찾고, 아니면 닉네임 접두(2~16자, 운영자 이름과 같은 정규화·숨은 문자 거절)로 찾는다. 대소문자를 무시하고 바이트 순서로 정렬해 인덱스(`auth_accounts_nickname_lookup`)를 쓴다. 한 쪽에 20개, 다음 쪽 cursor는 마지막 행의 ID와 정렬 키다.
- 상세 열람은 감사 기록을 먼저 남기고, 기록에 실패하면 아무것도 보여 주지 않는다.
- 삭제된 계정은 매치 상세에서 빈 좌석(`deleted`)으로 채워 참가 인원을 유지한다.
- 데일리 기록은 공개 시간 순위와 같은 순서(검증 시간·실수·완료 시각·ID)로 50개까지, 닉네임과 검증 시간이 있는 기록만 보여 준다.
- 최근 24시간 활동은 게임의 `PublicEndReason::completed`와 같은 기준으로 센다. 서버 오류와 취소만 중단이고 이탈로 끝난 판은 완료다.

**조회 화면 (#273, P2-4)** — 첫 화면은 대시보드다. 메뉴는 운영(대시보드·실시간 방·매치), 이용자(이용자 검색·데일리), 기록(작업 현황·감사 로그), 관리(운영자·내 계정) 순서이고 만든 화면만 넣는다.

| 주소 | 권한 | 내용 |
|---|---|---|
| `/dashboard` | `read_operations` | 관측 상태, readiness·입장·복구 격리, 실시간 숫자 6칸, 24시간 활동, 운영 상태(점검·공지·스위치·미처리 신고, #325), 주간 NSM(최근 8주)과 D7, 작업 요약 |
| `/live` | `read_operations` | 진행 매치(ID 끝 6자리 강조·종류·경과·참가자)와 방(공개 여부·이름·인원·상태·방장). 50개씩 이전/다음 |
| `/players`, `/players/{id}` | `read_players` | 검색(계정 ID·닉네임 앞부분·매치 ID, 20개씩 더 보기), 상세(최근 매치 20개·데일리 완료 수) |
| `/matches/{id}` | `read_players` | 종료 사유·시간·규칙 hash, 좌석별 참가자·결과 |
| `/dailies` | `read_players` | 날짜별 완료·시간 검증 수, 고른 날의 기록 50개 |
| `/jobs` | `read_operations` | 작업마다 마지막 성공·실패와 최근 20개 |

- 대시보드와 실시간 화면은 10초마다 백그라운드 요청(`X-Liar-Admin-Background`)으로 다시 읽는다. 이 갱신은 유휴 시간을 늘리지 않는다. 다시 읽기에 실패하면 마지막 값을 남기고 "마지막으로 확인한 상태"임을 함께 표시한다. 탭이 숨어 있는 동안에는 자동으로 읽지 않고, 다시 보이면 바로 한 번 읽는다([#339](https://github.com/crystal23733/search-mine/issues/339)). 화면을 보지 않는 동안 운영자 API와 DB를 쓰지 않기 위해서다. 수동 새로고침은 언제나 된다.
- 24시간 신규 가입 수(`auth_accounts.created_at > now() - 1일`)는 `auth_accounts(created_at)` 인덱스로 센다. 10초마다 계정 표 전체를 읽지 않기 위해서다(#339). 매치 수는 기존 `online_match_results(recorded_at)` 인덱스를 쓴다.
- 운영자 웹 글꼴(IBM Plex Sans KR 400·600·700, JetBrains Mono)은 woff2만 싣는다. 패스키를 쓰는 브라우저는 모두 woff2를 읽으므로 woff 대체 파일은 배포물에 넣지 않는다(#339). 한글 글꼴은 글자 범위별로 나뉜 `@font-face`라 CSS 크기의 대부분은 그 범위 목록이다.
- 관측 표시는 서버 시각 기준 "관측 시각 · N초 전"이다. 30초 이상 지나면 지연으로 강조한다. 게임 서버가 응답하지 않으면 실시간 칸은 0이 아니라 "자료 없음"(—)이고, 마지막 관측 시각이 있으면 함께 보인다.
- 24시간 활동이 `null`(격리 중)이면 "복구 확인 중이라 표시하지 않음"으로 보인다. 주간 지표가 비어 있으면 "아직 계산된 주가 없음", D7의 `retained`가 `null`이면 "계산 중"이다. 미완결 집계는 "미완결", 미완결이면서 계산한 지 30분이 지나면 "오래됨"(ADR0068 기준)을 붙인다.
- 작업은 최근 90일 기록이 없으면 "기록 없음"이고 실패와 구분한다.
- 이용자 상세는 열람이 감사에 남는다는 안내와 화면에 없는 정보(provider 신원·세션·동의·IP)를 함께 보인다. 상세와 매치에서 계정은 상세 링크로, 봇은 "봇", 삭제된 계정은 "삭제된 계정", 닉네임을 정하지 않은 계정은 "닉네임 없음"으로 보인다.
- 실시간 화면에 무효 종료·이름 초기화 같은 명령 버튼은 P3 전까지 없다. 참가자 칩에는 연 안전 칸/총수와 재연결 중·나감 표시가 붙는다(#278). 진행이 없으면 "—"다. 검색어는 화면 상태에만 두고 주소나 브라우저 저장소에 남기지 않는다.
- 숫자와 시각은 언어와 관계없이 24시간제, 경과 시간은 `분:초`, 데일리 기록 시간은 `분:초.밀리초`다.

### 제재와 기록 관리 (FR21)

```mermaid
stateDiagram-v2
    [*] --> Active: 제재 명령 커밋
    Active --> Expired: ends_at 도달
    Active --> Lifted: 해제 명령
    Active --> Removed: 계정 삭제 cascade
    Expired --> Removed: 계정 삭제 또는 보존 1년 경과
    Lifted --> Removed: 계정 삭제 또는 보존 1년 경과
    Removed --> [*]
```

| 게임 진입점 | 확인하는 제재 | 거절 응답 |
|---|---|---|
| 빠른 대전·친구 방(1:1) 생성/참가 | `play_suspension` | 403 `account_restricted`(종류·종료 시각·사유 코드) |
| 다인 방 생성/참가/준비/시작 | `play_suspension` | 같음 |
| 공식 데일리 시작 ticket·제출 | `play_suspension` | 같음. 로컬 연습은 계속 가능 |
| 공개 데일리 순위 | `ranking_exclusion`, 기록 무효화 | 순위에서 제외(오류 아님) |
| 신고 제출 | `play_suspension` | 같음(보복 신고 방지) |
| 닉네임 설정 | 닉네임 초기화 후 | 기존 온보딩 강제. 이전 닉네임 재사용은 제한하지 않음 |
| 내 정보·동의·로그아웃·계정 삭제 | 없음 | 항상 허용(권리 보존) |

- 판정은 `SanctionGate` 포트 하나로 모은다. 기존 admission composition이 이 포트를 필수 의존성으로 받으므로 새 진입점이 검사를 빠뜨리면 컴파일·조립 단계에서 드러난다. 검사는 매 입장 시 인덱스 조회로 하고 캐시하지 않는다.
- **진입 거절 계약 ([#286](https://github.com/crystal23733/search-mine/issues/286), P3-2)**: 거절 내용은 공개 프로토콜 `AccountRestriction {kind: "play_suspension", ends_at: 초 또는 null(영구), reason: 조치 사유 코드}` 하나다. 응답은 각 경로의 기존 모양을 따른다. 로비 `403 {"error":"account_restricted","restriction":…}`, 방 `403 {v, server_time_ms, payload:{type:"restricted", restriction}}`, 데일리 `403 {"code":"account_restricted","restriction":…}`.
  - 검사하는 명령: 로비 `queue_join`·`room_create`·`room_join`·`ready(true)`, 방 `create`·`join`·`ready(true)`·`start`, 데일리 `start`·`submit`·`submit-timed`. 상태 조회·취소·준비 해제·나가기·방 설정·내보내기·데일리 정의·내 기록·heartbeat는 검사하지 않는다.
  - 검사 시점은 세션과 권위를 확인한 뒤, 명령을 실행하기 전이다. 활성 정지(`lifted_at IS NULL`이고 끝나지 않음)가 여럿이면 가장 늦게 끝나는 것(영구 우선)을 돌려준다. 조회는 부분 인덱스 한 번이고 1초 상한이며, 실패하면 `unavailable`로 거절한다(fail closed).
  - `lobby_router`·`daily_router`는 `SanctionGate`를 필수 인자로 받는다. 기본 구현이나 생략 경로는 없다.
  - 공개 데일리 순위는 복원되지 않은 무효화 기록과, 순위를 읽는 시각에 활성인 `ranking_exclusion` 계정의 기록을 뺀다. 원본 기록·replay·보존 기한은 그대로라 복원·기간 종료 뒤 같은 자리로 돌아온다.
- 진행 중인 판은 정지 후에도 끝까지 진행한다. 상대의 공정한 결과를 위해서다. 즉시 끝내야 하면 owner가 `MatchVoid`를 따로 실행한다.
- 이용자는 8언어 안내에서 제재 종류·종료 시각·사유를 본다. 운영자 신원과 내부 메모는 보이지 않는다.
- **이용자 제한 안내 ([#288](https://github.com/crystal23733/search-mine/issues/288), P3-4)**:
  - 게임 웹은 세 거절 모양(로비·방·데일리)을 각 클라이언트에서 엄격하게 읽어 하나의 `AccountRestricted` 실패로 바꾼다. `restriction`의 종류·사유가 모르는 값이거나 필드가 더 있으면 지금처럼 일반 오류로 본다.
  - 빠른 대전·친구 방, 다인 방, 공식 데일리 화면은 일반 오류 문구 대신 같은 제한 안내를 보인다. 안내는 제목, "온라인 대전과 공식 데일리 이용 정지", 종료 시각(이용자 언어와 기기 시간대, 시간대 이름 포함) 또는 "해제 전까지", 사유 이름, 계속 쓸 수 있는 것(로컬 연습·튜토리얼·내 정보·동의·로그아웃·계정 삭제), 이의 제기는 약관의 문의처라는 문장, 그리고 로컬 연습·내 정보·약관 링크다. 요약 문장은 `role="alert"`로 한 번 읽힌다.
  - 안내는 다시 요청하기 전까지 그대로 둔다. 시간이 지나 정지가 끝나면 다음 시도가 그대로 통과한다. 제출 중에 정지되면 같은 안내를 보이고, 이미 있는 보류 제출 처리 방식은 바꾸지 않는다.
  - 8언어 문구는 게임 웹 로케일에만 둔다. 운영자 콘솔은 사유 코드와 그 이름(ko/en)만 보이고 이용자 문구 미리보기는 두지 않는다. 콘솔이 게임 웹 문구를 가져오면 두 앱의 분리 검사와 문구 원천이 둘로 갈라지기 때문이다.
  - **정책과 켜기**: 개인정보 처리방침·약관에 넣을 제재 처리 문구 초안은 [제재 정책 초안](../workflow/sanction-policy-draft.md)에 있다. 운영자가 법률 검토 뒤 8언어로 공개 설정(`public-site.json`)에 반영한다. 운영 compose의 `LIAR_OPS_COMMANDS`는 운영자 환경파일 값을 따르고 기본값은 `disabled`다. 켜는 순서는 [컨테이너 배포 절차](../workflow/container-deployment.md#제재-명령-켜기)에 둔다.

```mermaid
sequenceDiagram
    autonumber
    actor P as 정지된 이용자
    participant Web as 게임 웹
    participant Lobby as 로비 HTTP
    participant Gate as SanctionGate
    participant PG as 게임 DB
    P->>Web: 빠른 대전 시작
    Web->>Lobby: POST 대기열 입장
    Lobby->>Gate: 계정 활성 제재 확인
    Gate->>PG: account_sanctions 활성 행 조회
    PG-->>Gate: play_suspension · ends_at · reason_code
    Gate-->>Lobby: 제한
    Lobby-->>Web: 403 account_restricted
    Web-->>P: 8언어 안내 · 종료 시각 · 내 정보와 로컬 연습 링크
```

### 신고 (FR22)

- 신고는 같은 매치(최근 24시간 결과)나 현재 같은 방에 있던 상대만 대상으로 한다. 서버가 참여 관계를 확인한다.
- 사유 코드: `offensive_nickname`, `offensive_room_name`, `abusive_play`, `cheating_suspected`. 자유 텍스트는 받지 않는다.
- 신고 당시 화면에 보이던 닉네임 또는 방 이름(이미 공개된 문자열, 최대 32 grapheme)을 증거 스냅샷으로 저장한다.
- 같은 신고자·대상·맥락 중복은 하나로 합친다. 신고자당 하루 10건 상한을 둔다. 신고 수만으로 자동 제재하지 않는다.
- 신고자에게는 접수 여부만 알리고 처리 결과는 알리지 않는다.

```mermaid
sequenceDiagram
    autonumber
    actor R as 신고자
    participant Web as 게임 웹 결과 화면
    participant Rep as reports HTTP
    participant PG as 게임 DB
    actor Mod as moderator
    participant Api as admin-server
    participant Ops as 게임 ops listener
    R->>Web: 상대 닉네임 신고 · 사유 코드
    Web->>Rep: POST /api/v2/reports
    Rep->>PG: 참여 관계 · 중복 · 일일 상한 · 신고자 제재 확인
    Rep->>PG: player_reports 삽입 · 표시 문자열 스냅샷
    Rep-->>Web: 202 접수
    Mod->>Api: 신고 큐 조회
    Api->>PG: ops_read.reports
    Mod->>Api: 닉네임 초기화와 함께 처리
    Api->>Ops: AccountResetNickname
    Api->>Ops: ReportResolve · sanction_id 연결
    Ops->>PG: 신고 상태 actioned
```

```mermaid
stateDiagram-v2
    [*] --> Open: 접수
    Open --> Actioned: 제재와 연결해 처리
    Open --> Dismissed: 기각
    Open --> Removed: 신고자 또는 대상 계정 삭제
    Actioned --> Removed: 생성 후 90일 또는 계정 삭제
    Dismissed --> Removed: 생성 후 90일 또는 계정 삭제
    Removed --> [*]
```

**플레이어 신고 접수 계약 ([#306](https://github.com/crystal23733/search-mine/issues/306), P5-1).** 신고는 개인정보(신고 관계와 공개 문자열)를 남기므로 처리 명령과 같은 정책 조건으로만 받는다.

- **켜기**: `POST /api/v2/reports`는 `LIAR_OPS_COMMANDS=enabled`일 때만 있고, 그 밖에는 경로가 없어 404다. 신고를 처리할 P5 명령과 같은 조건이라 처리할 수 없는 신고를 모으지 않는다. service-status의 `features.player_reports`는 스위치와 이 켜기가 모두 참일 때만 참이다. 스위치가 꺼지면 503 `feature_disabled`다. 점검은 신고를 막지 않는다(게임 진입이 아니다).
- **요청**: 세션 쿠키·Origin·CSRF가 필요하고 query 없이 `application/json` 512바이트 이하다. 본문은 `{v:1, context, reason}`이고 모르는 필드는 거절한다. `context`는 `{kind:"match", match_id, seat}` 또는 `{kind:"room", room_id, seat}`다. 화면은 다른 사람을 계정 ID가 아니라 자리 번호로만 알므로 대상도 자리 번호로 고르고 계정은 서버가 찾는다. `reason`은 사유 코드 4개 중 하나다. 자유 텍스트와 증거 문자열은 받지 않는다.
- **매치 대상**: 신고자와 대상이 같은 저장된 결과에 있고, 결과가 DB 시각으로 24시간 안에 저장됐고, 대상 자리가 사람이어야 한다. 사유는 `abusive_play`·`cheating_suspected`와, 닉네임이 보이는 다인 라운드(결과에 `room_id`가 있음)의 `offensive_nickname`이다. 1:1 대전 화면은 상대 닉네임을 보이지 않으므로 닉네임 신고가 없다.
- **방 대상**: 신고자와 대상이 지금 같은 다인 방의 멤버여야 한다(게임 서버 메모리의 방). 자리는 방 멤버 자리다. 사유는 `offensive_nickname`과, 대상이 방장일 때의 `offensive_room_name`이다.
- **같은 거절**: 자기 자신, 없는 매치·방, 신고자가 없던 맥락, 24시간이 지난 매치, 빈 자리·봇, 방장이 아닌 대상의 방 이름 신고, 닉네임이 없는 대상의 닉네임 신고는 모두 404 `not_found`다. 무엇이 있는지 알려 주지 않는다. 맥락과 맞지 않는 사유는 400 `malformed`다.
- **증거 문자열**: `offensive_nickname`은 방에서는 멤버로 보이던 닉네임을, 다인 라운드에서는 대상의 지금 닉네임(없으면 404)을 저장한다. `offensive_room_name`은 지금 방 이름을 저장한다. 다른 사유는 문자열을 저장하지 않는다. 모두 서버가 읽은 공개 값이다.
- **제한**: 정지된 신고자는 403 `account_restricted`와 제한 안내 본문을 받는다. 같은 신고자·대상·맥락은 첫 한 건만 남기고, 다시 보내면 사유가 달라도 202다. 새 신고는 신고자당 최근 24시간 10건까지이고 11번째는 429 `report_limit`이다. 같은 신고자의 동시 신고는 트랜잭션 잠금으로 줄 세워 상한을 넘지 않는다. 세션·계정별 초당 요청 상한(429 `rate_limited`)도 둔다.
- **응답**: 접수는 202 `{v:1}`뿐이다. 처리 결과·대상·신고 ID를 돌려주지 않는다. 로그에 계정 ID와 문자열을 남기지 않는다. 신고 수로 자동 제재하지 않는다.
- **저장과 보존**: `player_reports`의 신고자·대상은 `auth_accounts`를 참조해 계정을 지우면 함께 지워진다. 처리 근거 `sanction_id`는 제재가 지워지면 null이 된다. 생성 후 90일이 지나면 상태와 상관없이 보존 정리가 지운다. `liar_app`은 SELECT·INSERT·DELETE와 처리 열 UPDATE만 갖는다.

**신고 처리와 방 조치 명령 계약 ([#307](https://github.com/crystal23733/search-mine/issues/307), P5-2).** 명령 세 개를 제재와 같은 경로·서명·receipt·멱등 규칙으로 처리하고, 제재와 같이 `LIAR_OPS_COMMANDS=enabled`에서만 받는다. 매치 무효 종료(`match_void`)는 새 종료 사유가 core·결과 저장·게임 웹 디코더·8언어 문구까지 바꾸므로 [#311](https://github.com/crystal23733/search-mine/issues/311)로 나눴다.

| `kind` | 필드 | 최소 역할 |
|---|---|---|
| `report_resolve` | `report_id`, `resolution` | moderator |
| `room_close` | `room_id`, `reason`(조치 사유) | moderator |
| `room_reset_name` | `room_id`, `reason`(조치 사유) | moderator |

- **신고 처리**: `resolution`은 `{outcome:"dismissed", reason}` 또는 `{outcome:"actioned", reason, sanction_id}`다. 기각 사유는 `no_violation`·`insufficient_evidence`이고, 조치 사유는 제재와 같은 4개다. `sanction_id`는 null이거나(방 이름 초기화처럼 제재가 아닌 조치) 먼저 만든 제재의 ID다. 신고 처리는 제재를 만들지 않는다. 제재는 따로 명령으로 만들고 그 ID를 잇는다.
  - 결과: 없는 신고는 `not_found`다. open 신고는 `applied`이고 상태·처리 시각(DB)·처리 운영자·처리 사유·`sanction_id`를 한 번에 바꾼다. `sanction_id`의 제재가 없거나 신고 대상이 아닌 계정의 것이면 `conflict`이고 아무것도 바꾸지 않는다. 이미 처리된 신고는 같은 결론(상태와 `sanction_id`가 같음)이면 `unchanged`, 다르면 `conflict`다. `result_ref`는 신고 ID다.
  - 신고자·대상에게 처리 결과를 알리지 않는다.
- **방 닫기**: 대기 방과 라운드 준비 중(예약 단계)인 방은 바로 닫는다. 준비 중이던 예약은 모두가 나간 것과 같이 취소된다.
  - 카운트다운·진행 중인 방은 닫히는 중(`closing`)이 된다. 참가·준비·설정·내보내기·시작은 `room_closed_by_operator`로 거절하고, 공개 목록에서 빠지며 초대 코드로도 들어올 수 없다. 나가기는 된다. 라운드 결과를 저장해 결과 단계가 되면 순위표를 볼 수 있게 두었다가, 라운드가 끝나고 60초가 지나면 닫는다. 카운트다운이 취소돼 대기로 돌아가면 바로 닫는다.
  - 결과 단계의 방은 라운드가 끝난 지 60초가 지났으면 바로 닫고, 아니면 60초가 될 때 닫는다.
  - 닫힐 때 그때의 멤버마다 안내를 하나씩 10분 동안 남긴다. 안내가 남은 계정이 방 없이 상태를 조회하면 한 번은 `room_closed_by_operator` 오류를 받고, 그 뒤로는 방 없음이다. 새 방을 만들거나 참가하면 안내는 지워진다. 방 상태에는 닫히는 중일 때만 `closing: true`가 있다.
  - 결과: 없는 방은 `not_found`, 이미 닫히는 중이면 `unchanged`, 그 밖은 `applied`다. `result_ref`는 방 ID다.
- **이름 초기화**: 방 이름을 지금 방장의 닉네임으로 바꾼다. 방 이름은 모두에게 같은 글자로 보이므로 언어와 무관한 값을 쓴다. 이미 그 이름이면 `unchanged`다.
  - 대기·결과 단계는 방장이 설정을 바꾼 것과 같이 모든 준비를 푼다. 준비 중이면 예약을 취소하고 대기로 돌린다. 카운트다운·진행 중에는 진행 중인 라운드를 건드리지 않고 이름만 바꾼다.
  - 결과: 없는 방은 `not_found`다. `result_ref`는 방 ID다.
- **방 명령의 receipt**: 효과가 게임 서버 메모리에 있어 DB transaction에 넣을 수 없다. receipt 조회(있으면 digest를 비교해 그대로 돌려줌) → 로비 lock 안에서 효과 → receipt 기록 순서다. 같은 키의 시도는 키 단위 transaction advisory lock으로 줄을 서므로 효과는 한 번만 실행되고, 늦은 쪽은 먼저 저장된 receipt를 받는다. receipt 기록이 실패하면 효과는 남고 503이다. 같은 키로 다시 보내면 그때 상태로 판단해(`unchanged`·`not_found`) receipt를 남긴다.
- **저장**: `player_reports`에 처리 사유 `resolution_reason`을 더한다. open이면 null이고, 기각이면 기각 사유, 조치면 조치 사유만 된다. `liar_app`의 처리 열 UPDATE에 포함한다.
- **게임 웹**: 이 단계에서는 새 오류 코드와 `closing` 필드를 받아들이기만 하고 기존 일반 문구로 보인다. 8언어 안내와 버튼 상태는 [#309](https://github.com/crystal23733/search-mine/issues/309)다.
- **운영자 서버**: 감사 종류 `report.resolve`·`room.close`·`room.reset_name`과 대상 `report`·`room`을 더해 같은 명령을 감사에 남길 수 있게 한다. 콘솔 API와 화면은 [#308](https://github.com/crystal23733/search-mine/issues/308)이다.

### 공지·점검·기능 스위치 (FR23)

**공지**: 제목 최대 40 grapheme, 본문 최대 280 grapheme의 평문이다. 링크와 HTML은 쓰지 않고 방 이름과 같은 NFC·제어문자·방향 제어 문자 정책을 적용한다. en은 필수이고 없는 언어는 en으로 대체한다. 공개 `GET /api/v1/service-status?locale=`가 활성 공지·점검 예고·공개 스위치 상태를 15초 캐시로 제공한다. 공지 배너는 홈·방 목록·데일리·규칙·내 정보·대기/결과 화면에만 표시하고 **플레이·튜토리얼 진행 중에는 표시하지 않는다**.

**점검**: 기존 정상 종료 drain(ADR0096)은 프로세스 종료용이라 되돌릴 수 없다. 운영 점검을 위해 같은 lock·취소 경로를 쓰는 되돌릴 수 있는 `AdmissionGate` 상태를 추가한다.

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Scheduled: MaintenanceSchedule · 공지 예고
    Scheduled --> Open: MaintenanceCancel
    Scheduled --> Paused: starts_at 도달 · 새 입장 중지 · 대기열과 대기 방 정리
    Paused --> Open: ends_at 도달 또는 MaintenanceEndNow
    Open --> Draining: SIGTERM 정상 종료
    Paused --> Draining: SIGTERM 정상 종료
    Draining --> [*]: 기존 drain 완료 후 종료
```

- Paused에서는 새 대기열·방 생성·방 시작·공식 데일리 시작을 거절한다. 진행 중인 판, 재접속, 결과 저장, 내 정보는 계속 동작한다.
- 배포를 위해 재시작해야 하면 Paused에서 진행 판이 0이 된 것을 대시보드로 확인한 뒤 기존 호스트 절차(SIGTERM drain)를 쓴다. 콘솔이 컨테이너를 재시작하지 않는다.
- 점검 종료를 잊지 않도록 `ends_at`에 자동으로 Open으로 돌아간다. 게임 서버가 재시작되면 DB의 점검 창을 읽어 상태를 복원한다.

**기능 스위치**(기본값 모두 켜짐):

| 키 | 끄면 |
|---|---|
| `quick_match` | 빠른 대전 시작 거절(`feature_disabled`). 진행 판 영향 없음 |
| `friend_rooms` | 1:1 친구 방 생성/참가 거절 |
| `multiplayer_rooms` | 다인 방 생성/참가/시작 거절. 공개 방 목록은 빈 상태와 안내 |
| `bot_backfill` | 10초 후 봇 대신 대기 지속과 취소 안내 |
| `daily_official` | 공식 데일리 시작/제출 거절. 로컬 연습은 유지 |
| `player_reports` | 신고 버튼 비활성 |
| `ads` | 광고 태그 준비와 요청 0. service-status를 확인할 수 없으면 광고를 요청하지 않음(fail-closed) |

게임 데이터 변경은 모두 게임 서버를 거치므로 게임 서버는 명령 커밋 직후 메모리 상태를 바로 바꾼다. 폴링이 없고 재시작 때 DB에서 읽는다. 변경은 `revision` CAS로 동시 수정을 막는다.

**명령과 저장 계약 ([#298](https://github.com/crystal23733/search-mine/issues/298), P4-1).** 명령 여섯 개를 제재와 같은 경로·서명·receipt·멱등 규칙으로 처리한다. 메모리 반영과 진입 집행은 아래 #299 계약이다.

| `kind` | 필드 | 최소 역할 |
|---|---|---|
| `notice_publish` | `notice_id`, `notice_kind`(`info`·`incident`), `starts_at`(초, null이면 지금), `ends_at`(초), `texts`, `reason` | moderator |
| `notice_withdraw` | `notice_id`, `reason` | moderator |
| `maintenance_schedule` | `window_id`, `starts_at`, `ends_at`, `texts`, `reason` | owner |
| `maintenance_cancel` / `maintenance_end_now` | `window_id`, `reason` | owner |
| `switch_set` | `key`(7개), `enabled`, `revision`(읽은 값), `reason` | owner |

- **ID**: `notice_id`·`window_id`는 콘솔 대화상자가 만든다([#300](https://github.com/crystal23733/search-mine/issues/300) 계약). 점검 예약은 같은 ID로 `maintenance` 종류 공지를 함께 만든다. 그 공지는 예약 순간부터 점검이 끝날 때까지 보인다.
- **사유 코드**: `planned_maintenance`·`incident_response`·`service_announcement`·`abuse_mitigation`·`issued_in_error` 하나를 모든 P4 명령에 쓴다. 메모는 게임 서버로 보내지 않는다.
- **문구 검사**(ops-protocol 한 함수를 두 서버가 쓴다): 언어는 8언어 allowlist 안에서 겹치지 않고 en이 있어야 한다. 앞뒤 공백을 지우고 NFC로 맞춘다. 제목은 1~40 grapheme·160바이트, 본문은 1~280 grapheme·1120바이트이고 본문만 줄바꿈(`\n`)을 4개까지 쓴다. 제어·zero-width·방향 제어 문자는 거절한다. 화면은 문구를 텍스트로만 그리고 링크를 만들지 않는다.
- **시간 검사**: 형식이 틀리면(`ends_at ≤ starts_at`, 공지 30일 초과, 점검 5분 미만·24시간 초과) 400이다. 지금 시각과 비교하는 검사는 DB 시각으로 하고 결과 `conflict`로 남긴다. 시작이 60초보다 과거이거나 30일보다 뒤, 끝이 이미 지난 경우다.
- **결과**: 기존 `applied`·`unchanged`·`not_found`에 `conflict`를 더한다. `conflict`는 끝나지 않은 공지가 이미 3개(점검 공지 포함), 이미 쓰인 공지·창 ID, 취소·종료되지 않은 점검 창과 겹침, 점검 공지의 직접 철회(점검 취소·종료로 닫는다), 시작한 점검의 취소, 시작 전 점검의 즉시 종료, 스위치 `revision` 불일치다. 공지·점검 변경은 한 transaction 잠금으로 줄을 세워 동시에 와도 한도와 겹침 검사가 맞다. receipt에 남으므로 같은 키는 같은 답을 받는다. 이미 철회·종료된 공지 철회, 끝난 점검의 취소·종료, 같은 값의 스위치는 `unchanged`다. `result_ref`는 공지·점검 창 ID다. 게시·예약은 만들었을 때만, 철회·취소·종료는 대상이 있으면(`conflict` 포함) 두고, 스위치는 두지 않는다.
- **상태는 시각에서 읽는다**: 공지는 `withdrawn_at`이 없고 `starts_at ≤ now < ends_at`이면 보인다. 점검 창은 `cancelled_at`이 있으면 취소, `now < starts_at`이면 예약, `starts_at ≤ now < ends_at`이면 Paused, 그 뒤는 종료다. 즉시 종료는 `ends_at`을 지금으로 당기고 `ended_early_at`을 남긴다. 연결된 공지도 함께 철회(취소)되거나 같은 시각에 끝난다. 시각에서 읽으니 상태를 바꾸는 예약 작업이 없다.
- **켜기**: `LIAR_OPS_COMMANDS`는 `disabled`(기본)·`operations`(P4 명령만)·`enabled`(모두)다. 켜지지 않은 명령은 경로가 꺼진 것과 같은 404다. 공지·점검·스위치는 개인정보를 다루지 않아 정책 반영 전에도 `operations`로 켤 수 있다. 제재·신고는 `enabled`만 받는다.
- **크기**: 8언어 공지가 8KiB를 넘을 수 있어 명령 본문 상한을 16KiB로 올린다. 다른 경로는 그대로다.
- **보존과 권한**: 공지와 점검 창은 끝나거나 철회·취소된 지 1년 뒤 receipt 정리 작업이 지운다(문구·창은 cascade). `liar_app`은 공지·창에 SELECT·INSERT·DELETE와 철회·종료 열 UPDATE, 문구에 SELECT·INSERT·DELETE, 스위치에 SELECT와 값 열 UPDATE만 가진다. 스위치 7행은 migration이 켜짐·revision 0으로 만든다.

**진입 집행과 service-status 계약 ([#299](https://github.com/crystal23733/search-mine/issues/299), P4-2).**

- **메모리 상태**: 게임 서버의 `ServiceControl`이 끝나지 않은 공지(문구 포함)·취소되지 않고 끝나지 않은 점검 창·스위치 7개를 메모리에 둔다. 시작할 때 DB에서 읽고, 읽지 못하면 시작하지 않는다(점검 중인데 열린 채로 뜨지 않게). 새로 `applied`된 P4 명령은 응답 전에 DB에서 다시 읽는다. 다시 읽지 못하면 마지막 상태를 유지하고 1초마다 성공할 때까지 다시 시도한다. 그 밖의 폴링은 없다.
- **gate 상태**는 벽시계 초에서 계산한다: 어떤 창이 `starts_at ≤ now < ends_at`이면 Paused, 아니면 앞으로 시작할 창이 있으면 Scheduled, 아니면 Open이다. 그래서 `starts_at`·`ends_at`에 저절로 바뀌고 재시작해도 같은 상태로 돌아온다. SIGTERM drain은 기존대로이고 `GET /ops/v1/live`의 `admission`은 `open`·`scheduled`·`paused`·`draining`(drain이 우선)이다.
- **정리**: 로비는 자기 lock 안에서 매 tick(20ms)과 명령마다 gate를 읽는다. Paused로 들어가는 첫 순간 빠른 대전 대기열, 아직 시작하지 않은 1:1 코드 방, 판이 없는 다인 대기 방을 비운다. 이미 준비 중인 매치·라운드와 진행 판은 계속한다. 비워진 사람은 다음 상태 조회에서 대기 없음으로 보이고 이유는 service-status의 점검으로 안내한다([#301](https://github.com/crystal23733/search-mine/issues/301)). 같은 lock에서 거절하므로 정리 직후 새로 들어오는 경로가 없다.
- **거절 표**: 상태 조회·취소·나가기·준비 해제·heartbeat·재접속·결과·내 정보·동의는 언제나 계속한다. 제재 게이트를 먼저 묻고 그다음 gate를 묻는다.

| 진입 | Paused | 스위치 off |
|---|---|---|
| 빠른 대전 `queue_join` | `maintenance` | `quick_match` → `feature_disabled` |
| 1:1 코드 방 `room_create`·`room_join` | `maintenance` | `friend_rooms` → `feature_disabled` |
| 1:1 코드 방 `ready:true` | `maintenance` | 계속 |
| 다인 방 `create`·`join`·`start` | `maintenance` | `multiplayer_rooms` → `feature_disabled` |
| 다인 방 `ready:true` | `maintenance` | 계속 |
| 다인 방 공개 목록 `list` | 계속 | 빈 목록 |
| 공식 데일리 `start` | `daily_maintenance` | `daily_official` → `daily_feature_disabled` |
| 공식 데일리 `submit`·`submit-timed` | 계속(결과 저장) | `daily_feature_disabled` |

- **응답 모양**: 로비는 503 `{"error":"maintenance"|"feature_disabled"}`, 다인 방은 503 `RoomPayload::Error`의 같은 두 코드, 데일리는 503 `{"code":"daily_maintenance"|"daily_feature_disabled"}`다.
- **`bot_backfill` off**: 10초가 지난 대기표도 봇을 받지 않고 사람끼리만 짝을 짓는다. 다시 켜면 다음 tick에 지난 대기표가 봇을 받는다. `player_reports`·`ads`는 서버 진입이 없고 service-status로만 알린다(신고 API는 P5).
- **service-status**: `GET /api/v1/service-status?locale=<8언어>`. `locale`이 없으면 en, 다른 값이나 다른 query는 400 `{"error":"malformed"}`다. 쿠키를 읽지 않고 `Cache-Control: public, max-age=15`로 답한다. 공개 nginx도 이 경로의 200만 15초 캐시로 두고 나머지 `/api/`는 `no-store` 그대로다. 본문은 `{v:1, server_time, notices, maintenance, features}`다. `notices`는 지금 보이는 공지(시작 순, 최대 3개)의 `{id, kind(info·incident·maintenance), locale, title, body, starts_at, ends_at}`이고 요청 언어가 없으면 en 문구와 `locale:"en"`을 준다. `maintenance`는 진행 중인 창 또는 가장 먼저 시작할 창의 `{starts_at, ends_at, active}`이거나 null이다. `features`는 스위치 7개의 켜짐 값만이다. 운영자·사유·revision·메모는 없다. DB가 없는 구성에서는 503 `{"error":"unavailable"}`이고, 화면은 이때 광고를 요청하지 않는다(fail-closed).

**콘솔 명령과 화면 계약 ([#300](https://github.com/crystal23733/search-mine/issues/300), P4-3).** 운영자 화면은 제재와 같은 `POST /api/commands`로 P4 명령 여섯 개를 보낸다.

- **권한**: `manage_notices`(moderator)는 공지 게시·철회, `manage_service`(owner, 재인증)는 점검 예약·취소·즉시 종료와 스위치 변경이다. 세 화면의 조회는 `read_operations`(viewer)다. 게임 서버도 `required_role`로 다시 확인한다.
- **처리 순서**: 세션·명령 상한(시간당 30회)·명령별 권한(`manage_service`는 재인증, 403·428) → 본문 검사(빈 키·메모, `checked()`의 문구·시간 형식, 재입력 값이 오면 400) → 감사 `requested` → 정규화한 명령 전송 → 결과 감사 → 응답. 복구 격리는 보지 않는다. 이용자 데이터가 아니고, 복구 중에도 점검을 걸어야 할 수 있기 때문이다.
- **ID**: 공지·창 ID는 대화상자가 열릴 때 한 번 만들고 `command_key`와 따로 둔다. 문구를 고쳐 키가 바뀌어도 ID는 그대로다. 응답을 못 받은 게시가 실제로는 적용됐다면 고친 재전송은 이미 쓰인 ID라 `conflict`가 되어 같은 공지가 둘로 늘지 않는다. 대화상자를 닫으면 ID도 버린다.
- **감사**: 동작은 `notice.publish`·`notice.withdraw`·`maintenance.schedule`·`maintenance.cancel`·`maintenance.end_now`·`switch.set`이다. 대상은 `notice`·`maintenance_window`(ID)와 `switch`(키), `reason_code`는 서비스 사유 코드다. `requested`의 detail은 게시가 `notice_kind`·`starts_at`(지금 시작이면 없음)·`ends_at`·`locales`, 예약이 `starts_at`·`ends_at`·`locales`, 스위치가 `enabled`·`revision`이고 메모를 더한다. 문구 자체는 게임 DB 공지에 1년 남으므로 감사에 복사하지 않는다. 결과 대응과 감사 보정은 제재 명령과 같고, 결과에 `conflict`가 있다.
- **조회** `GET /api/service`: 조회 상한을 쓰고 격리 중에도 열리며 감사를 남기지 않는다. 본문은 `{now, live, notices, windows, switches}`다.
  - `notices`: 아직 보이거나 시작 전이거나, 끝나거나 철회된 지 30일 안의 공지를 시작 최신순 50개. `{id, kind, state(scheduled·showing·ended·withdrawn), starts_at, ends_at, withdrawn_at, reason, created_by, withdrawn_by, texts}`.
  - `windows`: 같은 기준의 점검 창. `{id, state(scheduled·active·ended·cancelled), starts_at, ends_at, ended_early, reason, created_by, closed_by, close_reason}`.
  - `switches`: 7개 `{key, enabled, revision, reason, updated_at, updated_by}`. 바뀐 적 없으면 사유·시각·변경자가 null이다.
  - 운영자는 지금 이름으로 보이고 지워진 운영자는 null이다. 상태는 view가 DB 시각으로 계산한다. view는 `ops_read.service_notices`·`ops_read.maintenance_windows`·`ops_read.service_switches`다.
- **화면**: 메뉴 운영 그룹에 공지·점검·기능 스위치를 더한다. 권한이 없는 버튼은 보이지 않는다(viewer는 조회만, moderator는 공지까지).
  - `/notices`: 상태·종류·기간·en 제목·언어 수·작성자 표. 시작 전이거나 보이는 안내·장애 공지에만 철회 버튼이 있다. 점검 공지는 점검 화면에서 닫는다. 새 공지 대화상자는 종류(안내·장애), 시작(지금 또는 시각), 끝, 8언어 중 고른 언어의 제목·본문(남은 글자 수, en 필수), 사유, 메모 순서다. 문구는 텍스트로만 보이고 링크를 만들지 않는다.
  - `/maintenance`: 현재 입장 상태와 진행 매치 수(관측 시각), 점검 창 표. 예약 버튼과 시작 전 창의 취소, 진행 중 창의 지금 종료 버튼이 있고 모두 재인증을 거친다. 예약 대화상자는 시작·끝(5분~24시간)과 8언어 안내 문구다. 이 화면은 10초마다 백그라운드로 다시 읽는다.
  - `/switches`: 키마다 이름, 끄면 생기는 일, 상태, 마지막 변경자·사유·시각, 켜기·끄기 버튼(재인증)이다. `conflict`면 "다른 변경이 먼저 반영됐습니다"를 보이고 표를 다시 읽어 최신 revision으로 다시 시도하게 한다.
  - 시각 입력은 운영자 브라우저 시간대이고 표시는 24시간제와 시간대 이름이다. 결과 문구와 응답 없음·거절 안내는 제재 대화상자와 같다.

**게임 웹 안내 계약 ([#301](https://github.com/crystal23733/search-mine/issues/301), P4-4).** 게임 웹은 service-status를 읽어 공지·점검·꺼진 기능을 8언어로 알리고, 광고는 확인된 켜짐에서만 준비한다. 서버가 언제나 다시 확인하므로 화면 판정은 안내와 버튼 상태만 정한다.

- **읽기**: `ServiceStatusPort`가 `GET /api/v1/service-status?locale=<화면 언어>`를 쿠키 없이, 브라우저 사본을 다시 확인하며(`no-cache`) 읽는다. 공개 nginx의 15초 캐시가 서버 부하를 막는다. 2.5초 제한, 16KiB 상한, 모르는 필드·종류는 읽기 실패다. 앱 시작, 문서가 보이고 온라인인 동안 60초마다, `online`·다시 보일 때·언어를 바꿀 때, 그리고 `maintenance`·`feature_disabled`·`daily_maintenance`·`daily_feature_disabled` 거절을 받은 직후에 읽는다. 한 번에 하나만 보낸다. 이 읽기에는 쿠키·계정·기기 식별 값이 없으므로, 무계정 연습·저장 안내 시험의 "요청하지 않은 서버 호출 0" 검사에서 인증 bootstrap과 함께 예외로 둔다. 광고·OAuth 등 다른 호출은 그대로 0이다.
- **실패**: 읽기에 실패해도 마지막으로 받은 공지·점검·스위치 값은 그대로 쓴다(마지막 서버 판정 유지). 처음 읽기 전이거나 한 번도 못 읽었으면 아무 버튼도 막지 않고 서버 거절로 안내한다.
- **시각**: `server_time`과 받은 순간의 차이로 서버 시각을 추정해, 다음 읽기를 기다리지 않고 공지 끝과 점검 시작·끝을 화면에서 바로 바꾼다.
- **배너**: 머리 아래 `공지` 영역에 보이는 공지를 시작 순으로 둔다. 공지마다 종류(안내·장애·점검)와 제목을 요약으로, 본문은 펼치면 보이게 하고(`details`) 글자로만 그린다(링크·HTML 없음, `lang`은 받은 문구 언어). 점검이 잡혀 있으면 화면 언어로 "점검 예정 시작~끝" 또는 "점검 중 · 끝에 다시 열림"을 더한다.
  - 경로: 홈 `/`, 방 목록 `/rooms`, 데일리 `/daily`·`/daily/rankings`·`/daily/official`, 규칙 `/rules`, 내 정보 `/me…`, 결과 `/results`, 대기 `/queue`·`/friends`. 연습·튜토리얼·배우기·설정·정책·동의·로그인 화면에는 없다.
  - 같은 경로라도 보드가 `countdown`·`playing`인 동안은 숨긴다. 판이 끝난 결과 화면에는 다시 보인다.
- **진입 버튼**: 점검 중이면 빠른 대전 찾기, 친구 방 만들기·참가, 다인 방 만들기·참가·시작, 공식 데일리 시작을 비활성으로 두고 끝 시각과 함께 이유를 보인다. 스위치가 꺼지면 해당 버튼만 같은 방식이다(`quick_match`·`friend_rooms`·`multiplayer_rooms`·`daily_official`). 진행 판·재접속·결과·내 정보·로컬 연습·오프라인 연습은 막지 않는다.
  - 서버 거절 코드는 같은 문구로 보이고 상태를 바로 다시 읽는다. 다인 방 꺼짐이면 공개 목록 자리에 꺼짐 안내를 둔다. `bot_backfill` 꺼짐이면 대기 화면의 "봇까지 n초" 대신 봇이 들어오지 않으니 사람을 기다리거나 취소할 수 있다고 알린다.
  - `player_reports`는 신고 버튼(P5)이 생길 때 같은 방식으로 쓴다. 지금은 읽기만 한다.
- **광고(fail-closed)**: 광고 문서 게이트는 `adsAllowed()`가 참일 때만 메시지 준비(광고 태그 삽입)와 광고 로드를 한다. 참은 마지막 읽기가 성공했고 `features.ads`가 켜짐일 때뿐이다. 첫 답을 기다리는 동안·실패·꺼짐이면 태그 준비와 요청이 0이다. 이미 시작한 문서에서 거짓이 되면 동의 철회와 같이 새 문서로 바꾼다.
- **접근성**: 배너는 360px에서 가로 스크롤이 없고, 요약은 키보드로 열고 닫는다. 새 공지는 소리 내 끼어들지 않는다(`aria-live` 없음). 비활성 버튼 옆 이유 문구는 버튼과 `aria-describedby`로 묶는다.

### 방·매치 운영 (FR24)

방 닫기·이름 초기화의 세부 규칙은 위 [#307 계약](#신고-fr22)을 따른다.

- `RoomClose`: 대기 방은 즉시 닫고 참가자에게 `room_closed_by_operator`를 보낸다. 진행 중인 방은 현재 라운드를 끝낸 뒤 닫는다(새 라운드 시작 금지).
- `RoomResetName`: 방 이름을 기본 이름(방장 닉네임 기반)으로 바꾸고 준비 상태를 기존 규칙대로 초기화한다. 신고 처리와 함께 쓴다.
- `MatchVoid`([#311](https://github.com/crystal23733/search-mine/issues/311)): 기존 서버 장애 abort와 같은 결과(승패·순위 없음, null 결과)로 끝낸다. 플레이어에게는 "운영 조치로 무효"를 표시한다. owner 전용이고 재인증·사유·매치 ID 끝 6자리 재입력이 필요하다. 결과를 특정 플레이어에게 유리하게 바꾸는 명령은 없다.

**매치 무효 명령 계약 ([#311](https://github.com/crystal23733/search-mine/issues/311), P5-2b).** 제재와 같은 경로·서명·receipt·멱등 규칙이고 `LIAR_OPS_COMMANDS=enabled`에서만 받는다.

| 명령 | 필드 | 역할 |
|---|---|---|
| `match_void` | `match_id`(1:1 매치·봇전 ID 또는 다인 라운드 ID), `reason`(`cheating_suspected`·`abusive_play`·`stuck_match`) | owner, 재인증(`void_matches` 권한) |

- **종료**: core에 종료 사유 `OperatorVoid`를 더한다. 서버 장애 abort와 같이 승자·순위가 없고(`winner: null`, 다인 라운드 순위 null), 공개 결과는 `reason: "operator_void"`, `outcome: "abort"`, `completed: false`다. 카운트다운 중이어도 같은 사유로 끝난다. 끝난 뒤에는 보통 종료와 같이 결과를 저장하고(경과 시간·seed·자리별 통계 포함) 접속한 참가자에게 종료 화면을 보낸다. 시작 전의 다인 라운드는 시작 전 취소와 같이 결과를 남기지 않고 방으로 돌아간다(종료 화면은 같은 사유).
- **결과**: 게임 서버 메모리의 진행 중 매치를 이번에 끝냈으면 `applied`(result_ref는 매치 ID). 이미 `operator_void`로 끝났으면 `unchanged`, 다른 사유로 끝났으면 `conflict`이고 저장 결과는 그대로다. 메모리에 없으면 저장된 결과를 읽어 같은 규칙으로 판단하고, 결과도 없으면 `not_found`다. 매치 actor가 2초 안에 답하지 않거나 우편함이 가득 차면 503이다. 종료 대기(drain) 중에도 진행 중인 매치는 무효로 끝낼 수 있다.
- **receipt**: 방 명령과 같은 메모리 명령이다(키 단위 lock → receipt 조회 → 효과 → 기록). 기록이 실패해 다시 보내면 이미 무효로 끝난 매치라 `unchanged`가 된다.
- **저장과 집계**: `online_match_results.reason`과 제품 이벤트 `end_reason`에 `operator_void`를 더한다. 개인 결과·내 정보 집계는 `outcome: abort`로 서버 장애 무효와 같이 센다. 운영 최근 활동은 `server_failure`·`cancelled`·`operator_void`를 중단된 매치로 센다.
- **게임 웹**: 온라인·방 결과 디코더가 `operator_void`를 받아들이고, 경기 끝 화면·최근 결과·방 결과에 "운영 조치로 무효가 되었습니다"를 8언어로 보인다. 운영자 신원·사유·메모는 보이지 않는다.
- **운영자**: 감사 `match.void`(대상 `match`, facts 없음, 사유만). 권한 `void_matches`(owner, 재인증)를 새로 둔다. 콘솔 버튼과 끝 6자리 재입력은 #308이다.

**신고 큐와 방·매치 조치 콘솔 계약 ([#308](https://github.com/crystal23733/search-mine/issues/308), P5-3).** 운영자 서버는 신고를 `ops_read` view로 읽고, 처리와 방·매치 조치는 이미 있는 `POST /api/commands`로 게임 서버에 보낸다. 새 명령은 없다.

- **읽기 view `ops_read.player_reports`**: 신고 ID, 사유, 맥락 종류·ID, 대상 계정 ID와 지금 닉네임, 신고 당시 문자열, 상태, 접수·처리 시각(초), 처리 사유, 제재 ID, 처리 운영자 ID, 같은 대상이 받은 신고 수(보존 중인 전부)다. 신고자 계정은 view에 없다. 처리에 필요하지 않고, 신고한 사람을 보호하기 위해서다. 다른 개인 view와 같이 복구 중에는 비어 있다.
- **조회 `GET /api/reports?status=&reason=&after=`**: 권한은 `read_players`(모든 역할)이고 복구 중에는 423 `quarantined`다. `status`는 `open`(기본)·`actioned`·`dismissed`·`all`, `reason`은 신고 사유 4개 중 하나다. 한 쪽에 20개이고, 미처리는 오래된 순, 나머지는 최근 순이다. cursor는 마지막 행의 접수 시각(초)과 ID다. 응답에는 요약(미처리 수, 24시간 접수 수, 40시간이 지난 미처리 수, 사유별 미처리 수, 최근 30일 처리 수와 처리 시간 p90)과 서버 시각이 있다. 처리 운영자는 운영자 목록의 지금 이름이다. 목록은 검색과 같이 감사에 남기지 않는다. 대상 상세를 열면 그때 남는다.
- **화면 `/reports`**(메뉴 "이용자"의 이용자 검색 다음): 요약 4칸, 상태 탭, 사유 필터, 표(경과·사유·대상·당시 문자열·맥락·누적·처리)다. 대상은 이용자 상세로, 매치 맥락은 매치 상세로 잇는다. 방 맥락은 방 ID 앞 8자리다. 40시간이 지난 미처리는 경과를 강조한다. 처리된 신고는 결과·사유·처리자·시각을 보인다. 메뉴의 미처리 수 배지는 [#325](https://github.com/crystal23733/search-mine/issues/325)에서 넣었다.
- **처리 시간 p90 ([#328](https://github.com/crystal23733/search-mine/issues/328), KR3)**: 처리 시각이 최근 30일(2,592,000초) 안인 신고(`actioned`·`dismissed`)의 "처리 시각 − 접수 시각"(초)에서 nearest-rank 90번째 백분위(`percentile_disc(0.9)`)다. 요약에 `resolved_month`(그 신고 수)와 `resolution_p90`(초, 처리한 신고가 없으면 `null`)으로 보낸다. 신고는 접수 뒤 90일 보존되므로 30일 안에 처리된 신고는 모두 남아 있다. 계정 삭제로 함께 지워진 신고는 빠진다. 미처리 신고는 들어가지 않으므로 오래 기다리는 신고는 "40시간 넘은 미처리"가 따로 보인다. 화면 칸은 "처리 시간 p90 · 30일"이고 값은 "N시간 M분", 설명은 "처리 N건 · 미처리 제외"다. 48시간을 넘으면 위험 색이고, 처리한 신고가 없으면 "—"와 "30일 안에 처리한 신고 없음"이다. 이 값은 지표를 보이는 것이고 KR3 달성 판정은 공개 출시 뒤 실제 신고로 한다.
**대시보드 운영 상태와 신고 배지 ([#325](https://github.com/crystal23733/search-mine/issues/325)).** 점검이 진행 중인지, 꺼진 기능이 있는지, 처리할 신고가 쌓였는지를 대시보드 한 화면에서 보이고 신고 메뉴에 미처리 수를 단다. 새 view나 명령은 없고 이미 있는 읽기를 묶는다.

- **`DashboardView.service`**: 공지·점검 화면과 같은 행(`ops_read` 공지·점검 창·스위치)에서 계산한다. 진행 중 점검 창(여럿이면 가장 늦게 끝나는 것)과 다음 점검 창(예정 중 가장 이른 시작)은 ID·시작·끝 시각, 공지는 표시 중·예정 수, 스위치는 꺼진 키를 스위치 순서로 보인다. 서비스에 관한 정보라 복구 중에도 보인다.
- **`DashboardView.reports`**: 신고 큐 응답의 요약(미처리·24시간 접수·40시간 지난 미처리·사유별 미처리)과 같은 값이다. 복구 중(`recovery`가 `active`가 아님)에는 `null`이고 0으로 보이지 않는다.
- **`GET /api/reports/summary`**: 메뉴 배지용 요약만 돌려준다. 권한 `read_players`, 복구 중 423 `quarantined`, 감사 없음.
- **화면**: 대시보드에 "운영 상태" 카드(점검·공지·기능 스위치·미처리 신고 4칸)를 넣는다. 진행 중 점검은 끝 시각과 함께 경고 색, 다음 점검은 시작 시각, 없으면 "예정 없음"이다. 스위치는 모두 켜져 있으면 "모두 켜짐", 아니면 꺼진 수와 이름이다. 미처리 신고는 40시간 지난 수가 있으면 위험 색이고, 복구 중이면 "복구 확인 중"이다. 각 칸은 해당 화면(`/maintenance`·`/notices`·`/switches`·`/reports`)으로 잇는다.
- **신고 메뉴 배지**: `read_players`가 있는 운영자의 메뉴에서 "신고" 옆에 미처리 수를 보인다. 처음 한 번과 60초마다 백그라운드 요청(`X-Liar-Admin-Background`)으로 읽어 유휴 시간을 늘리지 않는다. 0이면 배지가 없고, 40시간 지난 미처리가 있으면 강조하며, 읽기에 실패하거나 복구 중이면 배지를 숨긴다. 숫자만으로 뜻이 전해지지 않으므로 화면 낭독용 이름은 "미처리 신고 N건"이다.

- **기각**: moderator 이상. 기각 사유(`no_violation`·`insufficient_evidence`)와 메모로 `report_resolve` dismissed를 보낸다.
- **조치**: moderator 이상. 대화상자에서 조치 하나를 고른다. 닉네임 초기화, 이용 정지·순위 제외(기간, 영구는 기존 제재와 같이 owner·재인증·닉네임 재입력), 방 맥락이면 방 이름 초기화·방 닫기, 그리고 "조치 없이 처리"(같은 대상의 다른 신고로 이미 조치한 경우)다. 조치 사유는 신고 사유로 미리 골라 둔다.
  - 실행하면 조치 명령을 먼저 보내고, 그 결과가 `applied`·`unchanged`일 때만 `report_resolve` actioned를 보낸다. `sanction_id`는 제재 명령이 `applied`로 돌려준 제재 ID이고, 그 밖(`unchanged`, 방 조치, 조치 없음)은 null이다. 조치 결과가 `not_found`·`conflict`면 신고는 처리하지 않고 결과를 알린다.
  - 두 명령은 각자 키를 갖는다. 응답을 못 받아 다시 누르면 같은 키로 다시 보내므로 조치가 두 번 적용되지 않는다. 신고 처리만 실패했을 때도 그대로 다시 누르면 된다.
- **실시간 방**: 방 행에 "이름 초기화"와 "방 닫기"(카운트다운·진행 중이면 "라운드 후 닫기")가 있고 `issue_sanctions`가 있는 역할에만 보인다. 확인창은 방 이름·방장·인원·상태와 조치 사유를 보이고 재입력은 없다. 공개 `LiveRoom`에 `closing`을 더해, 닫히는 중인 방은 "닫히는 중"으로 보이고 닫기 버튼이 없다. 운영 스택은 게임 서버와 따로 재시작하므로, `closing`이 없는 예전 게임 서버의 방은 닫히는 중이 아닌 것으로 읽는다.
- **실시간 매치**: 매치 행의 "무효 종료"는 `void_matches`(owner)에만 보인다. 확인창은 [재입력 확인](#위험-명령의-재입력-확인)의 순서를 따른다(매치 ID 전체와 끝 6자리 강조, 모드, 경과, 참가자 전원, 경고, 사유, 끝 6자리 입력, 패스키). 결과는 `applied` "무효 종료했습니다", `unchanged` "이미 무효 종료된 매치입니다", `conflict` "이미 종료된 매치입니다. 저장된 결과는 바뀌지 않았습니다", `not_found` "매치를 찾지 못했습니다"다.
- **운영자 서버의 재입력 비교**: `match_void`는 `confirmation`이 명령의 매치 ID 끝 6자리와 같을 때만 보낸다(앞뒤 공백 제거, 대소문자 무시, 64바이트 이하). 없거나 다르면 명령을 보내지 않고 `confirmation_mismatch` 거절을 감사에 남기고 400 `confirmation_mismatch`다. 비교에 읽기가 필요 없다. 방 명령과 신고 처리에 `confirmation`이 있으면 400 `invalid`다.
- **사유 칸 안내**: 제재(닉네임 초기화·정지·순위 제외)의 사유는 이용자 제한 안내에 보이므로 "이용자에게 안내되는 사유입니다"다. 방 조치·매치 무효·신고 기각(그리고 방 조치나 조치 없이 처리하는 신고)의 사유는 이용자에게 보이지 않으므로 "이용자에게는 보이지 않고 감사 기록에만 남습니다"다. 감사 로그는 기각 사유와 무효 사유도 이름으로 보인다.
- **명령 상한과 신고**: 조치하고 처리하는 신고 하나는 명령 2회(조치, 처리)를 쓰므로 운영자별 명령 상한(시간당 30회) 안에서 한 시간에 15건까지 처리한다. 기각과 조치 없이 처리는 1회다. 상한을 넘으면 기존과 같이 429 "요청이 너무 많습니다"이고 다시 보내지 않는다. 일괄 처리는 v1에 두지 않는다.

**게임 웹 신고 버튼과 운영 조치 안내 ([#309](https://github.com/crystal23733/search-mine/issues/309), P5-4).** 신고 API(#306)와 방 조치(#307)를 이용자 화면에 8언어로 잇는다.

- **버튼 위치**: 대상마다 "신고" 버튼이 있고 이름은 "{대상} 신고"다. 플레이·카운트다운·튜토리얼·로컬 연습·데일리 화면에는 없다.
  - 1:1 온라인 결과 화면: 상대가 사람이고 결과가 저장됐을 때(저장 확인 또는 서버 결과를 읽음) 상대 하나. 맥락은 `match`, 자리는 매치 성사 때 받은 내 자리의 반대다. 1:1은 상대 닉네임을 보이지 않으므로 사유는 부적절한 플레이·부정행위 의심이고, 대상 이름은 "상대"다.
  - 다인 방 대기·준비·결과 단계의 멤버 목록: 나를 뺀 멤버마다. 맥락은 `room`, 자리는 멤버 자리다. 사유는 부적절한 닉네임과, 대상이 방장이면 부적절한 방 이름이다.
  - 방 라운드 결과(결과가 저장된 순위표): 나를 뺀 자리마다. 맥락은 라운드 ID의 `match`, 자리는 순위표 자리다. 사유는 부적절한 플레이·부정행위 의심과, 닉네임이 보이면 부적절한 닉네임이다. 같은 화면의 멤버 목록 버튼과 헷갈리지 않게 이름은 "이번 라운드의 {대상} 신고"다. 닉네임이 가려진 자리는 "익명 플레이어 · 순위"로 구분한다.
- **대화상자**: 대상 이름, 사유 라디오(기존 사유 이름 문구), "신고하기"와 공통 대화상자의 "닫기"다. 자유 입력은 없다. "상대에게 신고한 사실을 알리지 않고, 처리 결과도 알려 드리지 않습니다."를 함께 보인다. 사유를 고르기 전에는 보내기 버튼이 꺼져 있다.
- **결과**: 202는 "신고를 접수했습니다."(같은 신고를 다시 보내도 같다)이고 대상의 버튼은 "신고함"으로 바뀐다. 이 버튼은 `aria-disabled`라 대화상자가 닫힌 뒤에도 초점을 받고 다시 열리지 않는다. 화면을 떠나면 잊어도 된다(서버는 같은 신고를 하나로 본다). 404 "신고할 수 없는 대상입니다. 24시간이 지났거나 더 이상 함께 있지 않습니다.", `report_limit` "24시간 동안 보낼 수 있는 신고 수를 넘었습니다.", `rate_limited` "잠시 뒤 다시 시도하세요.", `feature_disabled`·`unavailable`·연결 실패 "지금은 신고를 보낼 수 없습니다.", `account_restricted`는 기존 제한 안내, 로그인이 풀리면 기존 로그인 흐름이다. 무엇이 있는지 알려 주지 않는 서버 규칙을 화면도 따른다.
- **꺼진 버튼과 이유**: 이유를 버튼 옆에 보이고 버튼에 `aria-describedby`로 잇는다. service-status의 `features.player_reports`가 참이 아니면(스위치 꺼짐, 운영 명령이 꺼져 있어 정책 반영 전, 상태를 아직 모름) "지금은 신고를 받지 않습니다.", 로그인하지 않았으면 "로그인하면 신고할 수 있습니다.", 오프라인이면 "오프라인에서는 신고할 수 없습니다."다. 로컬 연습과 오프라인 플레이는 신고 기능과 무관하게 그대로다.
- **운영 조치 안내**: 닫히는 중(`closing`)인 방은 방 화면에 "운영 조치로 이 방은 진행 중인 라운드가 끝나면 닫힙니다. 새로 참가하거나 시작할 수 없습니다."를 상태 문구로 보인다. `room_closed_by_operator`는 "운영 조치로 방이 닫혔습니다."다. 서버는 닫힌 방에 있던 계정의 다음 상태 조회에 이 코드를 한 번 보내므로, 화면은 방을 비우고 이 문구를 보인다(다른 조회 실패처럼 "응답 없음"으로 바꾸지 않는다). 운영자 신원·사유·메모는 보이지 않는다. 운영 무효 종료 표시는 #311이다.
- **접근성**: 360px에서 넘치지 않고, 키보드로 열고 닫으며, 대화상자를 닫으면 연 버튼으로 초점이 돌아간다. 결과는 `role="status"`로 한 번 읽힌다.

### 위험 명령의 재입력 확인

없애거나 막으려는 **대상 자체의 식별자**를 다시 입력하게 해 대상을 잘못 고르는 실수를 막는다(2026-12-21 사용자 결정, #262).

| 명령 | 다시 입력할 값 | 확인창에 함께 표시 |
|---|---|---|
| 영구 정지·영구 순위 제외 | 대상의 현재 닉네임. 닉네임이 없는 계정(초기화 뒤 미설정)은 계정 ID 끝 6자리 | 계정 ID, 제재 종류, 막히는 기능 |
| 진행 매치 무효 종료 | 매치 ID 끝 6자리 | 게임 모드, 경과 시간, 참가자 닉네임 전원, "모든 참가자의 승패와 순위가 기록되지 않으며 되돌릴 수 없습니다" |

- 무효 종료에 닉네임을 쓰지 않는다. 참가자가 2~4명이고 같은 사람들이 재대결하면 닉네임으로 판을 구분할 수 없다.
- 실시간 매치 목록과 확인창은 같은 끝 6자리를 강조해 표시한다. 대소문자는 구분하지 않는다.
- 6자리는 확인용이다. 명령은 항상 전체 `match_id`로 실행하므로 끝자리가 같은 다른 매치에 영향이 없다.
- 순서는 사유 선택 → 재입력 일치 → 실행 버튼 활성화 → 패스키 재인증이다. admin-server도 입력값을 대상과 다시 비교하고, 다르면 명령을 보내지 않고 거절을 감사에 남긴다.
- 입력하는 사이 매치가 끝났으면 게임 서버가 거절하고 화면은 "이미 종료된 매치입니다"를 표시한다. 저장된 결과는 바뀌지 않는다.

## 데이터 모델

`ops_admin` schema는 admin-server만, 게임 운영 테이블은 게임 서버만 쓴다. `ops_read` schema의 view는 admin-server 조회 역할만 읽는다. 모든 migration은 기존 단일 forward 체인에 추가하고 기존 checksum을 바꾸지 않는다. schema 이름이 고정돼 있어 `ops_admin` DDL은 다시 실행해도 안전하게(`IF NOT EXISTS`) 쓴다. 게임 서버 시험이 한 DB의 여러 임시 schema에 같은 체인을 적용하기 때문이다.

### 운영자 계정·세션·감사 (`ops_admin`)

```mermaid
erDiagram
    operators ||--o{ operator_passkeys : "패스키"
    operators ||--o{ operator_sessions : "세션"
    operators o|..o{ operator_invitations : "발급"
    operator_invitations o|..o| operators : "소비해 생성"
    operator_invitations o|..o| operators : "복귀 대상"
    operator_invitations o|..o{ operator_auth_transactions : "초대 등록 거래"
    operators o|..o{ operator_auth_transactions : "복귀 등록 거래"
    operators ||..o{ operator_audit_events : "수행"

    operators {
        uuid id PK
        text display_name "2~32 grapheme"
        text role "viewer moderator owner"
        text status "active disabled"
        uuid created_by FK "null은 bootstrap"
        bigint created_at
        bigint disabled_at
        bigint revision
    }
    operator_passkeys {
        uuid id PK
        uuid operator_id FK
        bytea credential_id UK
        jsonb credential "공개키 · sign count · 백업 상태"
        text label
        bigint created_at
        bigint last_used_at
    }
    operator_sessions {
        uuid id PK
        uuid operator_id FK
        bytea token_hash UK
        bigint created_at
        bigint last_seen_at
        bigint idle_expires_at
        bigint absolute_expires_at
        bigint last_reauth_at
        bigint revoked_at
        text ceremony_kind "reauth passkey_add"
        jsonb ceremony_state "진행 중 패스키 확인 1건"
        bigint ceremony_expires_at
    }
    operator_invitations {
        uuid id PK
        bytea code_hash UK
        text role
        uuid created_by FK
        bigint expires_at
        bigint consumed_at
        uuid consumed_operator_id FK
        uuid returning_operator_id FK "복귀 초대의 대상"
    }
    operator_auth_transactions {
        uuid id PK
        bytea browser_hash UK "흐름 쿠키의 hash"
        text stage "passkey_register passkey_assert"
        uuid invitation_id FK "등록에만"
        uuid operator_id FK "복귀 등록에만"
        jsonb webauthn_state
        bigint expires_at
    }
    operator_audit_events {
        uuid id PK "UUIDv7"
        bigint occurred_at
        uuid operator_id FK "null은 미인증 거절"
        uuid request_id
        text action
        text target_kind
        text target_ref "내부 ID만"
        text outcome "requested succeeded failed denied"
        text reason_code
        uuid command_key
        jsonb detail "스키마 고정 · 개인정보 제외"
    }
```

- `ops_admin`의 시각은 기존 게임 인증 테이블과 같은 UTC epoch 초(`bigint`)다.
- 패스키 확인 상태는 서버만 읽는다. 상태는 한 번 꺼내면 비워지므로 같은 challenge를 두 번 쓸 수 없다.
- 운영자는 물리 삭제하지 않고 `disabled`로 바꾼다. 감사의 `operator_id`가 계속 의미를 가진다. 복귀 초대로 돌아오면 같은 행이 다시 `active`가 된다(#319·#322). 인증 거래의 `operator_id`는 복귀 등록에만 있다. 로그인 거래에는 운영자가 없고, 운영자는 패스키 응답으로 정해진다. 등록 거래에는 초대가 꼭 있고 로그인 거래에는 없다.
- `operator_audit_events`는 append-only다. 쓰기 역할은 INSERT/SELECT만 가지고 UPDATE/DELETE 권한이 없다. 보존 기간이 지난 행은 마이그레이션 역할이 소유한 `SECURITY DEFINER` 함수 `ops_admin.purge_expired_audit(batch)`만 지운다. 함수는 DB 시각으로 1년이 지난 행만 오래된 순으로 지우고, 호출하는 쪽은 시각을 넘기지 못한다([ADR0116](../adr/0116-operator-audit-and-passkey-retention.md), #340).
- 운영자 DB에는 외부 신원 식별자가 없다. #322 migration이 Google 단계의 열과 `operator_identities`를 지운다. 거절된 로그인 감사에는 저장된 패스키가 맞은 경우의 운영자 ID만 남긴다.

### 게임 운영 테이블 (게임 서버 소유)

```mermaid
erDiagram
    auth_accounts ||--o{ account_sanctions : "제재 대상"
    auth_accounts ||--o{ player_reports : "신고자"
    auth_accounts ||--o{ player_reports : "신고 대상"
    account_sanctions o|..o{ player_reports : "처리 근거"
    daily_completions ||--o| daily_completion_invalidations : "순위 무효화"
    service_notices ||--|{ service_notice_texts : "언어별 문구"
    service_notices o|..o| maintenance_windows : "점검 예고"

    account_sanctions {
        uuid id PK
        uuid account_id FK "계정 삭제 시 cascade"
        text kind "nickname_reset play_suspension ranking_exclusion"
        text reason_code
        timestamptz starts_at
        timestamptz ends_at "null은 영구"
        uuid issued_by_operator "FK 아님 · 내부 ID"
        timestamptz issued_at
        timestamptz lifted_at
        uuid lifted_by_operator
        text lift_reason_code
        uuid command_key UK
    }
    player_reports {
        uuid id PK
        uuid reporter_account_id FK
        uuid target_account_id FK
        text context_kind "match room"
        uuid context_id
        text reason_code
        text reported_text "공개 표시 문자열 스냅샷"
        text status "open actioned dismissed"
        timestamptz created_at
        timestamptz resolved_at
        uuid resolved_by_operator
        uuid sanction_id FK
    }
    daily_completion_invalidations {
        uuid completion_id PK,FK
        text reason_code
        timestamptz invalidated_at
        uuid invalidated_by_operator
        timestamptz restored_at
        uuid restored_by_operator
        text restore_reason_code
        uuid command_key UK
    }
    service_notices {
        uuid id PK
        text kind "info maintenance incident"
        timestamptz starts_at
        timestamptz ends_at
        text reason_code
        uuid created_by_operator
        timestamptz created_at
        timestamptz withdrawn_at
        uuid withdrawn_by_operator
        text withdraw_reason_code
        uuid command_key UK
    }
    service_notice_texts {
        uuid notice_id PK,FK
        text locale PK "8언어 allowlist"
        text title
        text body
    }
    maintenance_windows {
        uuid id PK
        uuid notice_id FK
        timestamptz starts_at
        timestamptz ends_at
        text reason_code
        uuid created_by_operator
        timestamptz cancelled_at
        timestamptz ended_early_at
        uuid closed_by_operator
        text close_reason_code
        uuid command_key UK
    }
    service_switches {
        text key PK
        boolean enabled
        bigint revision
        text reason_code
        uuid updated_by_operator
        timestamptz updated_at
    }
    ops_command_receipts {
        uuid command_key PK
        text command_kind
        bytea request_digest
        uuid operator_id
        text result_code
        text result_ref
        timestamptz accepted_at
    }
    ops_job_runs {
        uuid id PK
        text job "backup ledger retention metrics"
        text step "backup backup_prune ledger_capture 등"
        text outcome "succeeded failed"
        text result_code
        timestamptz started_at
        timestamptz finished_at
    }
```

- `unique(reporter_account_id, target_account_id, context_id)`로 중복 신고를 막는다. 활성 제재 조회용 부분 인덱스는 `(account_id, kind) WHERE lifted_at IS NULL`이다.
- 운영자 ID는 게임 테이블에서 FK 없이 UUID로만 남긴다. 게임 역할이 `ops_admin`을 참조하지 못하게 하기 위해서다.
- `ops_job_runs`는 게임 서버 역할(`liar_app`)이 INSERT하고, 같은 문장에서 90일이 지난 행을 100개까지 지운다. 그래서 `liar_app`은 이 표에 INSERT·DELETE와 `id`·`finished_at` 열 SELECT만 가진다. UPDATE는 없다. 호스트의 백업·원장 작업도 같은 역할로 한 줄을 기록한다(아래 [작업 결과 기록](#작업-결과-기록-271)).

#### 작업 결과 기록 (#271)

| 작업 | 단계(`step`) | 실행 | 기록 시점 |
|---|---|---|---|
| backup | `backup`, `backup_prune` | 호스트 timer → `deploy/maintenance.py` | 각 단계가 끝날 때마다 |
| ledger | `ledger_capture`, `ledger_prune` | 호스트 timer → `deploy/maintenance.py` | 각 단계가 끝날 때마다 |
| retention | `event_retention`, `optional_event_retention`, `metric_retention`, `source_retention`, `command_retention` | 게임 서버 안에서 1분마다 | 시작 후 첫 결과, 결과(성공/실패)가 바뀔 때, 같은 결과면 1시간마다 |
| metrics | `aggregation` | 게임 서버 안에서 1분마다 | 위와 같다 |

- 결과 코드는 짧은 영문 코드(`complete`, `failed`, `unavailable`, `invalid_clock` 등)만 쓴다. 파일 경로·키·용량·건수·개인정보는 남기지 않는다.
- **기록 실패는 작업 결과를 바꾸지 않는다.** 게임 서버는 기록에 실패하면 다음 주기에 다시 시도하고 작업은 그대로 계속한다. `maintenance.py`의 영수증과 종료 코드도 기록 여부와 무관하다.
- 호스트 작업은 Compose의 `job-record` 단계(PostgreSQL 이미지의 `psql`, `db_serving_password`)로 기록한다. 값은 psql 변수로 넘기고 DB의 CHECK가 다시 검사한다.
- 조회: `ops_read.job_runs`(90일 이내)와 `GET /api/jobs`(`read_operations`). 작업마다 마지막 성공·마지막 실패와 최근 기록을 보여 주며, 기록이 한 번도 없는 작업은 `null`이라 실패와 구분된다. 개인과 무관해 감사하지 않고 복구 확인 중에도 열린다.

### 조회 view와 DB 역할

```mermaid
flowchart LR
    App["liar_app · 게임 서버"] -->|"DML"| GameT["게임 테이블과 게임 운영 테이블"]
    App -->|"INSERT · 만료 행 DELETE"| JobT["ops_job_runs"]
    Jobs["호스트 백업·원장 작업 · liar_app으로 기록"] -->|"INSERT"| JobT
    Auth["liar_admin_auth · admin-server 풀1"] -->|"DML · 감사는 INSERT SELECT"| AdminS["ops_admin schema"]
    Auth -->|"EXECUTE · 1년 지난 감사만"| Purge["purge_expired_audit · SECURITY DEFINER"]
    Purge -->|"소유자 권한으로 DELETE"| AdminS
    Read["liar_admin_read · admin-server 풀2"] -->|"SELECT"| Views["ops_read view · security_barrier"]
    Views -->|"view 소유자 권한으로"| GameT
    Views --> JobT
    App -.->|"권한 없음"| AdminS
    Auth -.->|"권한 없음"| GameT
    Read -.->|"권한 없음"| GameT
    Owner["liar_owner · migration 전용"] -->|"DDL"| GameT
    Owner -->|"DDL"| AdminS
```

P2-1(#270)과 P2-2(#271)에서 만든 view다. 제재·신고·공지·스위치·점검 view는 그 기능의 단계에서 같은 방식으로 추가한다.

| view | 노출 컬럼 | 제외 |
|---|---|---|
| `ops_read.recovery_state` | 복구 상태(`active`/`sealed`/그 밖은 `quarantined`). 게임 서버가 시작할 때와 같은 DB·schema 조건 | - |
| `ops_read.account_lookup` | id, nickname, 소문자 정렬 키, 가입일·마지막 접속일(UTC 날짜) | identity·subject digest·credential·세션·동의 |
| `ops_read.match_summary` | match_id, 방 여부, 참가 인원, rules hash, 봇 포함 여부, 종료 시각, 길이, 종료 사유 (90일) | `secret_seed`·보드·입력 로그 |
| `ops_read.match_participants` | 좌석, 계정 ID, 현재 닉네임, 봇 여부, 결과, 연 안전 칸, 순위, 동점·기권 | 보드·게이지·lie |
| `ops_read.daily_records` / `daily_status` | 데일리 ID·날짜, 완료·검증 시간 수, 기록의 계정·닉네임·실수·검증 시간·완료 시각 (보존 기한 안) | replay 원문·digest |
| `ops_read.recent_activity` | 최근 24시간 완료·중단 매치 수, 새 계정 수 | 개별 행 |
| `ops_read.metrics` | 익명 집계 표의 값 그대로 (만료 전) | 원시 이벤트 |
| `ops_read.job_runs` (#271) | 작업·단계·성공/실패·결과 코드·시작/종료 시각 (90일) | 경로·키·용량·건수 |

- 이용자와 연결된 view는 복구 상태가 `active`가 아니면 빈 결과를 낸다. 서버도 같은 상태를 먼저 확인해 423으로 거절한다.
- 보존 조건(매치 90일, 데일리 기록 만료 시각)은 DB의 `now()`로 판단해 원본에서 논리 만료된 행을 보이지 않는다.
- view는 배포 schema(`public`)에서만 만든다. 게임 시험은 한 DB에 임시 schema 여러 개를 만들어 같은 migration을 적용하기 때문이다.
- `liar_admin_read`: LOGIN, `CONNECTION LIMIT 6`, `default_transaction_read_only=on`, `statement_timeout=3s`. admin-server는 이 역할로 최대 3연결의 별도 pool을 쓰고 연결마다 읽기 전용·2초 제한을 다시 건다. 권한은 `deploy/admin/admin-grants.sql`이 `ops_read` USAGE와 그 안의 SELECT만 주고 `public`·`ops_admin`은 회수한다. 새 view가 생기는 업데이트 뒤에는 `db-setup`을 다시 실행한다.

### 보존

| 데이터 | 보존 (제안) |
|---|---|
| 운영자·패스키 | 운영자 비활성화 후 1년, 이후 패스키 삭제 |
| 운영자 세션·인증 거래 | 세션은 만료 후 7일, 거래 5분 |
| 운영 감사 | 1년 (법률 검토 전 제안) |
| 제재 | 활성 기간 + 종료/해제 후 1년, 계정 삭제 시 즉시 cascade |
| 신고 | 생성 후 90일, 계정 삭제 시 cascade |
| 데일리 무효화 | 원본 완료 기록과 같은 수명(cascade) |
| 공지·점검 창 | 종료 후 1년 |
| 명령 receipt | 7일 |
| 작업 결과 | 90일 |

운영자·패스키와 운영 감사는 운영자 서비스가 지운다([ADR0116](../adr/0116-operator-audit-and-passkey-retention.md), #340). 시작할 때 한 번, 그 뒤 1시간마다 표마다 1000행까지 지운다. 기한은 DB 시각으로 판단한다. 운영자 행은 감사의 누가 했는지를 위해 남기고 패스키만 지운다. 비활성 운영자는 1년이 지나도 복귀 초대로 돌아올 수 있고, 복귀 등록은 원래 새 패스키를 만든다. 세션·인증 거래는 로그인을 시작할 때 함께 지우고, 게임 데이터(제재~작업 결과)는 게임 서버의 보존 작업이 지운다.

## 보안·개인정보·공정성 불변 조건

- **공정성**: 운영자 DTO·화면·로그·감사에 seed, 지뢰 위치, 상대 숨은 셀, lie 원본/대상, 게이지, 초대 코드가 없다. 진행 매치는 진행률과 연결 상태만 보인다. 결과 직접 수정 명령은 없다.
- **최소 수집**: 운영자는 외부 신원 제공자를 쓰지 않고 표시 이름과 패스키 공개키만 저장한다. 신고·제재는 사유 코드와 이미 공개된 표시 문자열만 저장한다. IP·User-Agent를 DB에 저장하지 않는다.
- **권리 보존**: 제재 중에도 내 정보·동의 변경·로그아웃·계정 삭제를 막지 않는다. 계정 삭제는 제재·신고 행도 함께 지운다.
- **광고·8언어**: 운영 콘솔에는 광고·외부 분석·service worker가 없다. 이용자에게 보이는 제재 안내·공지·스위치 안내·신고 UI는 8언어로 제공한다. 운영 UI 자체는 ko/en이다.
- **독립성**: 운영 컨테이너의 장애·재시작·조회 폭주가 게임 판정·연결·저장을 멈추지 않는다. ops listener는 동시 처리·크기·시간 상한을 가진다.
- **고지**: 제재와 신고 처리는 개인정보 처리방침과 약관(8언어)에 처리 목적·보존 기간·이의 제기 방법을 반영한 뒤 활성화한다.

STRIDE 요약은 [보안 설계](12-security.md#운영자-서비스-위협-경계-예정)에 둔다.

## 배포 구성

| 서비스 | 망 | 비고 |
|---|---|---|
| `server` | edge 비접속, app, db, outbound, **ops**(P2) | ops listener는 ops 망 주소에만 bind |
| `tailscale` | mgmt, ts_outbound | `tailscale serve`로 HTTPS 종료 후 admin-web 프록시. **Funnel 비활성**. ACL `group:liar-operators` → `tag:liar-admin:443`, 기기 승인·키 만료 사용 |
| `admin-web` | mgmt | 정적 SPA, `/api`만 admin-server로 프록시, 엄격 CSP와 HSTS·COOP·Permissions-Policy([ADR0115](../adr/0115-security-response-headers.md)) |
| `admin-server` | mgmt, **admin_db**, ops(P2) | 게임의 `db` 망에는 넣지 않는다. 인터넷으로 나가는 연결이 없다(#322에서 `admin_outbound` 제거) |
| `postgres` | db, **admin_db** | 기존과 같이 host 공개 포트 0. 두 망 모두 internal |
| `db-setup`, `bootstrap-owner` | admin_db | 호스트 관리자가 직접 실행하는 1회성 작업. 기본으로 시작하지 않는다 |

- **DB 망을 나눈다**: `db` 망에는 게임 서버도 있다. 운영자 API를 같은 망에 넣으면 두 서버가 서로 접속할 수 있게 되므로, PostgreSQL만 두 망에 걸치고 게임 서버와 운영자 API는 만나지 않게 한다. P2의 ops listener도 별도 `ops` 망으로만 연결한다.
- **운영자 DB 계정은 자동으로 만들지 않는다**: PostgreSQL 관리자 암호가 필요한 작업이라 `db-setup`을 호스트가 직접 실행한다. 연결 수를 8개로 제한해 게임의 연결을 뺏지 못하게 한다.
- **접속자 구분**: `tailscale serve`가 `X-Forwarded-For`를 접속 기기의 주소로 항상 덮어쓴다. nginx는 이 값을 `X-Real-IP`로 넘기고 클라이언트가 보낸 값은 버린다. 로그인 상한은 이 주소로 센다. 주소는 저장하거나 로그에 남기지 않는다.
- **로그**: 운영자 nginx는 요청 로그를 남기지 않는다. 접속 주소와 운영자가 본 경로(이용자·매치 ID)를 쌓지 않기 위해서다.
- **Tailscale 컨테이너**: 관리자 권한·커널 장치 없이 userspace 모드로 실행하고 Tailscale로 보내는 진단 로그를 끈다. 상태 디렉터리에는 기기 신분 키가 있으므로 호스트의 제한 디렉터리에 둔다.
- **백업**: 운영자 계정·패스키·감사는 백업하고, 세션·진행 중 로그인·초대는 백업하지 않는다. 복구만으로 예전 세션이나 초대가 살아나지 않는다. 다만 백업 이후의 비활성화는 되돌아가므로 [운영 절차](../workflow/operator-console.md#7-백업과-복구)로 다시 확인한다.

새 호스트 공개 포트는 없다. Tailscale은 바깥으로 나가는 연결만 쓰므로 공유기 포트포워딩 금지 원칙(NFR07)을 유지한다. 운영 스택은 별도 compose 파일로 게임 스택과 독립적으로 올리고 내린다. 비밀값(ops HMAC 키, DB 접속 주소, Tailscale auth key)은 파일 secret으로 두고 저장소·이슈에 넣지 않는다.

## 구현 단계와 검증

| 단계 | 내용 | 시나리오 |
|---|---|---|
| P1 기반 | ops-protocol, `ops_admin` migration·역할, admin-server 인증(bootstrap·초대·패스키·세션. 처음의 Google 단계는 #322에서 제거)·감사, admin-web 껍데기, 운영 compose·Tailscale runbook | TS46, TS47, TS55 |
| P2 조회 | `ops_read` view, ops listener 조회, 대시보드·이용자·매치·작업 화면 | TS48, TS55 |
| P3 제재 | 게임 운영 테이블(제재·무효화)·SanctionGate·명령·이용자 8언어 안내 | TS49, TS50 |
| P4 공지·점검·스위치 | AdmissionGate, service-status API, 공지 배너, 스위치 | TS52, TS53 |
| P5 신고·방/매치 | 플레이어 신고 UI/API, 신고 큐, RoomClose/RoomResetName/MatchVoid | TS51, TS54 |
| P6 실제 검수 | 실제 tailnet·패스키 기기·호스트 망 거부 확인(#24 연계) | TS46, TS55 |

각 단계는 별도 이슈와 PR로 진행한다. 시나리오→Red→Green→Refactor, 코어/도메인 95%·전체 80% 커버리지, 실DB·HTTPS·WS 검증을 적용한다. 설계 기록 병합만으로 기능이나 망 분리가 완료됐다고 보고하지 않는다.

## 열린 질문

1. (해소 2026-12-27) 운영 ts.net callback을 Google에 등록할 수 있는지 → Google을 쓰지 않고 패스키만으로 로그인한다([ADR0114](../adr/0114-operator-passkey-only-sign-in.md)).
2. 제재 회피(계정 삭제 후 재가입) 대응으로 제재 기간 동안 provider subject digest를 보관할지. 현재는 최소 수집을 우선해 보관하지 않는다.
3. 연락처 없이 이의 제기를 받는 방법. 후보는 제재당 1회 사유 코드 기반 이의 제기 버튼이다.
4. 감사 1년·제재 종료 후 1년 보존의 법률 검토. 정리 작업은 #340에서 제안 값으로 만들었고, 값이 바뀌면 함수·상수·위 표를 함께 고친다(#342).

근거: [Tailscale serve](https://tailscale.com/kb/1312/serve), [Tailscale ACL](https://tailscale.com/kb/1018/acls), [WebAuthn Level 3](https://www.w3.org/TR/webauthn-3/), [OWASP Session Management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html), [PostgreSQL security_barrier view](https://www.postgresql.org/docs/current/rules-privileges.html).
