# 22. 운영자 서비스와 관리망

> 2026-12-21 사용자 요청 · #258 · FR16, NFR01/02/05/07/08 · TS20/28/29/30/31/35 · [ADR0111](../adr/0111-operator-network-and-service.md)
> 현재 구현에는 내부 metrics CLI·헬스·백업/복구 도구가 있다. 아래는 운영자 웹/API의 목표 설계다. 서비스 구현과 운영 장비 검수는 후속 작업으로 진행한다.
> 2026-12-21 #260 후속: 사용자가 기능 범위(조회·제재·신고·공지/점검·스위치·방/매치 운영), Tailscale+패스키 접근, viewer/moderator/owner 역할을 선택했다. 화면·권한·ERD·시퀀스·디렉터리는 [설계23 운영자 콘솔](23-operator-console.md)과 [ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)가 구체화한다. 아래 '조회 중심'·'인증 방식 선정' 문구는 #258 당시 범위이며 설계23이 대체한다.

## 배포와 통신 경계

```mermaid
flowchart TD
    Player[게임 이용자] -->|HTTPS WSS| CF[Cloudflare]
    Operator[승인된 운영자 기기] -->|VPN 또는 사설 접근| Access[운영자 접근 게이트웨이]
    subgraph Edge[Edge망 - DMZ 역할]
        Connector[cloudflared] --> Nginx[게임 웹 Nginx]
    end
    subgraph Game[게임 서비스망]
        Server[Rust 게임 서버]
    end
    subgraph Mgmt[운영자 전용망]
        AdminWeb[admin-web] --> AdminApi[admin-server]
    end
    subgraph Data[데이터망]
        PG[(PostgreSQL)]
        Backup[별도 권한 백업 작업]
    end
    CF -->|기존 outbound Tunnel| Connector
    Nginx -->|게임 HTTP WS| Server
    Access -->|사설 HTTPS| AdminWeb
    Server -->|게임 서비스 DB 역할| PG
    AdminApi -->|제한 조회 및 관리 schema 역할| PG
    AdminApi -->|인증된 내부 상태 조회| Server
    Backup -->|전용 권한| PG
    Server -->|외부 HTTPS| OAuth[OAuth 제공자]
    AdminApi -->|허용된 인증 HTTPS| OAuth
```

초기 홈 미니 PC 한 대에서 Docker 네트워크·방화벽 정책과 별도 서비스/DB 역할을 사용한다. Edge·게임·데이터·운영망은 논리적 보안 구역이다. VLAN·서로 다른 VM/물리 호스트는 실제 장비·스위치·라우터 준비 후 동일 통신 정책을 검증하여 확장한다. 단일 호스트의 커널/관리자 권한 침해와 장애는 공유 위험으로 남는다.

| 출발 → 목적지 | 허용하는 통신 |
|---|---|
| 인터넷 → Cloudflare → Edge | 게임 HTTPS/WSS, 기존 outbound Tunnel 기반 |
| Edge → 게임 서비스 | Nginx에서 고정 게임 HTTP/WS upstream만 |
| 게임 서비스 → 데이터 | PostgreSQL 지정 포트와 기존 게임 serving 역할 |
| 운영자 기기 → 운영망 | 사설 접근 게이트웨이를 통과한 HTTPS, 운영자 인증 별도 검증 |
| 운영자 웹 → 운영자 API | 사설 HTTPS 정적 웹과 고정 API upstream, 운영자 세션 |
| 운영자 API → 데이터 | 승인된 조회 view 및 관리 schema의 제한 역할 |
| 운영자 API → 게임 서비스 | 별도 listener의 비공개 상태 조회, 서비스 간 인증·bounded 요청. 향후 관리 명령은 별도 설계 |
| 게임 서비스 → 외부 제공자 | 게임 OAuth/JWKS/Apple 철회에 필요한 HTTPS |
| 운영자 API → 승인된 인증 제공자 | 운영자 OAuth 교환/JWKS 등 필요한 HTTPS, 사설 callback origin과 제공자 등록 검수 |
| 마이그레이션/백업 작업 → 데이터 | 별도 owner/백업 권한의 제한 작업 |

나머지 경로는 기본 거부한다. 특히 Edge·게임 서비스에서 운영자 API로의 신규 연결, 인터넷/Edge/운영자 브라우저의 DB 직접 연결, 공개 게임 origin에서 관리 API/자산/내부 metrics 조회를 차단한다. DB와 게임 서비스의 host published ports는 0으로 유지한다. 운영자 HTTPS도 사설 접근 경로로만 제공한다. Docker 네트워크 연결 자체는 세부 포트/방향별 ACL을 충족하는지 시험하며 필요한 방화벽과 별도 listener를 구성한다.

## 서비스를 나누는 기준

| 구성 | 책임 |
|---|---|
| `apps/web` / `crates/server` | 기존 게임 UI, OAuth·매칭·권위 대전·공식 결과 및 사용자 권리 |
| `apps/admin-web` (예정) | 운영 현황·이용 통계·계정 조회용 사설 웹 UI |
| `crates/admin-server` (예정) | 운영자 인증/권한·제한 조회·감사 기록, 내부 관리 서비스 |
| 공유 라이브러리 | 필요한 공통 타입·도메인 유스케이스·디자인 토큰을 재사용하고 Rust 규칙 원천 유지 |

같은 모노레포에서 별도 workspace member, 빌드 산출물, 이미지, composition root, 세션, DB connection pool, secret으로 구성한다. 공개 게임 웹 빌드의 자산·라우트·service worker에서 운영자 화면 및 API를 제외한다. 공개 nginx의 게임 upstream과 운영자 사설 upstream을 별도로 관리한다. 운영자 컨테이너의 배포·재시작·오류가 진행 중인 게임의 연결·판정·저장을 중단시키지 않도록 자원 한도와 요청 상한을 둔다.

## 첫 운영 화면의 설계 범위

| 화면 | 계획한 조회 계약 |
|---|---|
| 운영 현황 | readiness, 활성 매치/연결 수, 대기열·용량, 장애 지표. 집계/스냅샷의 관측 시각과 미확인/지연 상태 표시 |
| 제품 통계 | 기존 익명 NSM/D7 집계와 표본·기간·완결성·stale, 기존 보존 기간 적용 |
| 이용자 조회 | 최소 내부 계정 ID·게임용 닉네임·보관 범위 내 필요한 상태만 제한 검색/페이지로 표시 |
| 백업·복구 현황 | 기존 작업의 성공/실패·최근 수행 시각·readiness/격리 상태, 비밀/파일 내용 제외 |

초기 관리 UI는 조회 중심으로 설계한다(#260에서 변경 기능까지 확장, [설계23](23-operator-console.md#범위와-제외)). 아직 수집하지 않는 실시간 지표는 내부 bounded 관측 경계를 추가한 후 연결하며, 관측 자료 없음은 0과 구분한다. 상세 계정 제재/해제, 서비스 제어, 구성 편집은 이후 기능 설계에서 작업별 권한·정책·인수 기준을 결정한다. 운영자 UI에 임의 SQL·쉘·Docker daemon 접근·백업 복원 실행 권한을 부여하지 않는다.

## 운영자 인증, 권한, 데이터

- 사전에 승인된 운영자 ID와 OAuth 제공자 subject digest를 별도 키로 생성·관리하며 MFA 등 강한 인증을 제공하는 운영자 인증 방식을 선정한다. 사설 네트워크 접속 뒤에도 서버가 로그인·현재 역할·세션 철회를 검증한다. 일반 게임 사용자 세션에 운영자 권한을 부여하는 공개 경로를 만들지 않는다.
- 운영자 세션은 게임과 분리된 host-only Secure/HttpOnly 쿠키·별도 키·만료/철회·CSRF/Origin 검사를 사용한다. 조회 역할과 향후 변경 역할을 서버에서 구분하고, 민감한 조작은 최근 재인증과 명시 확인을 요구하도록 설계한다.
- `liar_app` serving 역할, 운영자 조회 역할, 운영자 인증/감사 저장 역할, migration/backup 역할을 분리한다. 게임 서버는 운영자 관리 schema에 접근할 수 없도록 하고 운영자 API는 게임 데이터의 제한된 view만 조회한다. DB owner·superuser·DDL·임의 테이블 수정 권한은 별도 운영 절차에서 관리한다.
- 관리 UI/API·로그·감사 기록에 온라인 판 seed, 정답, 상대의 숨은 셀, OAuth credential/토큰/subject 원문, IP 및 불필요한 개인정보를 포함하지 않는다. 기존 조회/삭제·동의·보존 계약을 관리 view에도 적용한다. 관리자 화면에 광고·외부 분석 태그·오프라인 캐시를 넣지 않는다.
- 운영자 로그인/권한 변경, 제한 데이터 조회 및 향후 민감한 명령의 운영자 ID·시각·동작·대상 최소 식별자·결과/요청 ID를 접근 제한 감사 저장소에 기록한다. 보존 기간과 삭제/권리 요청 처리 방식은 실제 구현 전 정책과 함께 확정한다. 감사 데이터의 영구 보관이나 개인정보 확대를 전제하지 않는다.
- 후속 제재 등 변경 기능은 승인된 운영 유스케이스를 거쳐 현재 권한·대상·사유·멱등성을 검증하고 권위 게임 서버가 해당 정책을 집행한다. 게임 결과나 seed 직접 수정, 계정 삭제/철회/복구 gate 우회 경로를 두지 않는다.

## 검증 계획과 선행 조건

- 설계 기록 병합 후 구현 요청에 따라 운영자 인증·최소 DB 접근/감사 → 조회 API/웹 → 사설 네트워크·독립 배포 → 실제 장비 검수 순서로 진행한다. 실제 MFA/사설 HTTPS origin·OAuth callback 등록·사설 접속 수단·운영자 승인 절차·세부 권한 및 감사 보존 기간은 구현/운영 전에 확정한다.
- TS20/31: 공개 origin, 일반 게임 세션, 무권한/철회 운영자, 잘못된 origin/CSRF와 게임/운영 DB 역할 교차 시도를 실제 HTTPS·DB에서 거절하는지 검증한다.
- TS28: 공개 포트 0, 서비스 간 허용 연결/금지 연결/DB 직접 접속을 컨테이너 및 실제 사설 접속에서 비교한다. 운영자 서비스 중지/재시작·조회 폭주 중 실제 WS 대전과 결과 저장, quarantine에서의 사용자 데이터 조회 거부(격리 상태 자체는 표시)를 검증한다.
- TS29/35: 기간 만료·탈퇴·철회된 계정의 관리 조회 결과와 감사/로그 정보 최소화를 실DB에서 검사한다. seed·정답·credential 등 비밀값의 DTO/자산 노출을 점검한다.
- TS30: 별도 빌드·공개 게임 배포 산출물/라우트에 관리 UI/API가 없는지 검사하고 기존 게임 회귀·관련 coverage 및 CI를 확인한다.

근거: [Docker 내부 네트워크](https://docs.docker.com/compose/how-tos/networking/), [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/), [AWS 게임 세션 서비스 구조](https://docs.aws.amazon.com/gameliftservers/latest/developerguide/gamelift-howitworks.html), [PlayFab 운영자 역할](https://learn.microsoft.com/en-us/gaming/playfab/identity/dev-identity/permissions/playfab-user-roles).
