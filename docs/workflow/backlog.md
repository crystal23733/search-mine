# 마일스톤·작업 백로그

[#349](https://github.com/crystal23733/search-mine/issues/349) · M5 · FR17~19·NFR07/08·TS28/30/37~42/46 · [실행 환경](../design/02-deployment-network.md#운영체제별-실행-파일-349) · [검증](../verification/349-platform-launchers.md). #291·#249·#322 이후 OS별 테스트/배포 시작 파일을 제공한다. 실제 운영 장비는 #24·#341에서 검증한다.

## 운영자·게임 웹 점검 보완점 (2026-12-27)

2026-12-27 운영자·게임 웹 점검에서 나온 보완점이다. M5·M8 · NFR01/02/03/04/05/07/08 · TS20/21/27/30/46~51/54/55.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#332](https://github.com/crystal23733/search-mine/issues/332) | `cargo audit`·`yarn npm audit`를 로컬 검사에 넣고 알려진 취약점 정리 | [검증](../verification/332-dependency-audit.md) |
| [#333](https://github.com/crystal23733/search-mine/issues/333) | 남긴 예외(JS 빌드 도구)를 2027-03-31까지 다시 본다(chrono는 #347에서 교체) | 대기 |
| [#347](https://github.com/crystal23733/search-mine/issues/347) | 관리 중단된 chrono를 jiff로 바꾸고 Rust 감사는 경고도 실패로 | [ADR0117](../adr/0117-date-library-jiff.md)·[검증](../verification/347-replace-chrono.md) |
| [#335](https://github.com/crystal23733/search-mine/issues/335) | 두 nginx에 HSTS·COOP·Permissions-Policy, 운영자 nginx 로그 주석 정리 | [ADR0115](../adr/0115-security-response-headers.md)·[검증](../verification/335-security-headers.md) |
| [#337](https://github.com/crystal23733/search-mine/issues/337) | 게임 서버 응답 헤더 함수 8벌과 결과·신고 요청 제한기를 하나로, 제한기 정리는 초가 바뀔 때만 | [검증](../verification/337-server-http-shared.md) |
| [#338](https://github.com/crystal23733/search-mine/issues/338) | 게임 웹 방 화면 지연 로드, auth 응답 읽기·숫자 형식 중복 정리 | [검증](../verification/338-web-rooms-lazy.md) |
| [#339](https://github.com/crystal23733/search-mine/issues/339) | 운영자 콘솔 숨은 탭 새로고침 멈춤, 신규 가입 수 인덱스, 글꼴 woff2만 | [검증](../verification/339-admin-refresh-cost.md) |
| [#340](https://github.com/crystal23733/search-mine/issues/340) | 운영 감사 1년·비활성 운영자 패스키 1년 보존 정리(설계 먼저) | [ADR0116](../adr/0116-operator-audit-and-passkey-retention.md)·[검증](../verification/340-operator-retention.md) |
| [#341](https://github.com/crystal23733/search-mine/issues/341) | P6 실제 tailnet·기기 패스키·호스트 망 거부 검수(사용자 실장비, #24 선행) | 사용자 |
| [#342](https://github.com/crystal23733/search-mine/issues/342) | 제재·신고 정책 법률 검토와 8언어 고지 뒤 `LIAR_OPS_COMMANDS=enabled` | 사용자 |

## M9 SIGNAL MINES 그래픽 개편 (2026-12-22)

[#280 설계 기록](https://github.com/crystal23733/search-mine/issues/280) · [설계24](../design/24-signal-mines-art.md)·[ADR0113](../adr/0113-signal-mines-art.md), FR03/04/05/08/09/11/17/18·NFR02/03/06/08·TS56~58. 선행 #249 및 #280/PR281 병합·종료. [#282 제품 구현](https://github.com/crystal23733/search-mine/issues/282)에서 정적 에셋·공개 FX·화면 개편 및 로컬 웹/E2E 검증. [검증282](../verification/282-signal-mines-art.md). 기존 사람/실기기/성능 출구와 연계한다.

## M8 운영자 콘솔 (2026-12-21)

[#260 설계 기록](https://github.com/crystal23733/search-mine/issues/260) · M8 · FR19~24/NFR01/02/05/06/07/08 · US19~30 · TS46~55. 사용자 선택(전체 운영 기능·Tailscale+패스키·3역할)을 [운영자 콘솔 PRD](../product/22-operator-console-PRD.md)·[설계23](../design/23-operator-console.md)·[ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)에 반영한다. 문서/Mermaid 검사·리뷰/병합이 설계 출구다.

| 단계 | 내용 | 선행 | 시나리오 |
|---|---|---|---|
| P1 | ops-protocol·`ops_admin` migration/역할·admin-server 인증(bootstrap/초대/Google/패스키/세션)·감사·admin-web 껍데기·운영 compose·Tailscale runbook | #260 | TS46/47/55 |
| P2 | `ops_read` view·ops listener 조회·대시보드/이용자/매치/작업 화면 | P1 | TS48/55 |
| P3 | 제재·데일리 무효화·SanctionGate·이용자 8언어 안내 | P2 | TS49/50 |
| P4 | AdmissionGate·service-status·공지 배너·기능 스위치 | P2 | TS52/53 |
| P5 | 플레이어 신고 UI/API·신고 큐·방/매치 명령 | P3 | TS51/54 |
| P6 | 실제 tailnet·패스키 기기·호스트 망 검수(#24 연계) | P1~P5 | TS46/55 |

**P1 진행:** 2026-12-21 사용자가 `admin_design/`(저장소에 올리지 않는 디자인 원본)을 기준으로 구현 시작과 PR 병합 판단을 맡겼다.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#264](https://github.com/crystal23733/search-mine/issues/264) | 인증·역할·감사 서버, `ops_admin` DB, 권한·DTO 계약 | 병합·[검증](../verification/264-operator-access-server.md) |
| [#265](https://github.com/crystal23733/search-mine/issues/265) | 로그인·운영자 관리·내 계정·감사 화면 | 병합·[검증](../verification/265-operator-access-web.md) |
| [#266](https://github.com/crystal23733/search-mine/issues/266) | 독립 배포·Tailscale·DB 역할·runbook | 병합·[검증](../verification/266-operator-deployment.md)·[절차](operator-console.md) |
| [#319](https://github.com/crystal23733/search-mine/issues/319) | 비활성 운영자가 새 초대로 같은 계정에 돌아오기 | [검증](../verification/319-operator-rejoin.md) |
| [#322](https://github.com/crystal23733/search-mine/issues/322) | Google 단계를 없애고 초대 코드·패스키만으로 로그인([ADR0114](../adr/0114-operator-passkey-only-sign-in.md)) | [검증](../verification/322-operator-passkey-only.md) |
| [#325](https://github.com/crystal23733/search-mine/issues/325) | 대시보드 운영 상태(점검·공지·스위치·미처리 신고)와 신고 메뉴 배지 | [검증](../verification/325-dashboard-operations-summary.md) |
| [#328](https://github.com/crystal23733/search-mine/issues/328) | 신고 처리 시간 p90(최근 30일, KR3)을 신고 큐 요약에 표시 | [검증](../verification/328-report-resolution-p90.md) |
| [#330](https://github.com/crystal23733/search-mine/issues/330) | 명령 receipt와 성공 감사 주간 대조(KR2), 감사 로그의 대조 카드 | [검증](../verification/330-audit-reconciliation.md) |

**P2 진행:** 조회를 네 이슈로 나눈다. 화면(#273)은 세 API가 모두 병합된 뒤 시작한다.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#270](https://github.com/crystal23733/search-mine/issues/270) | `ops_read` view·`liar_admin_read` 역할·조회 API·열람 감사 | [검증](../verification/270-operator-read-models.md) |
| [#271](https://github.com/crystal23733/search-mine/issues/271) | 백업·원장·보존 정리·집계 작업 결과 기록과 조회 | [검증](../verification/271-operator-job-runs.md) |
| [#272](https://github.com/crystal23733/search-mine/issues/272) | 게임 서버 실시간 현황 내부 listener | [검증](../verification/272-ops-live-listener.md) |
| [#278](https://github.com/crystal23733/search-mine/issues/278) | 진행 매치의 진행률·연결 상태 게시 | [검증](../verification/278-live-match-progress.md) |
| [#273](https://github.com/crystal23733/search-mine/issues/273) | 대시보드·이용자·매치·실시간·데일리·작업 화면 | [검증](../verification/273-operator-read-web.md) |

**P3 진행:** 제재를 네 이슈로 나눈다. 명령(#285) 뒤에 진입 거절(#286)과 콘솔 화면(#287)을, 진입 거절 뒤에 이용자 안내(#288)를 한다. 명령 경로는 #288의 정책 문서 반영 전까지 운영에서 꺼 둔다.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#285](https://github.com/crystal23733/search-mine/issues/285) | 제재·기록 무효화 명령과 receipt | [검증](../verification/285-ops-commands.md) |
| [#286](https://github.com/crystal23733/search-mine/issues/286) | SanctionGate와 공개 순위 제외 | [검증](../verification/286-sanction-gate.md) |
| [#287](https://github.com/crystal23733/search-mine/issues/287) | 제재·무효화 명령 API와 콘솔 화면 | [검증](../verification/287-admin-commands.md) |
| [#288](https://github.com/crystal23733/search-mine/issues/288) | 제한 안내 8언어와 정책 반영 전 비활성 | [검증](../verification/288-restriction-notice.md) |

**P4 진행:** 명령과 저장(#298) 뒤에 진입 집행·service-status(#299)와 콘솔 화면(#300)을, 진입 집행 뒤에 게임 웹 안내(#301)를 한다. P4 명령은 개인정보를 다루지 않아 `LIAR_OPS_COMMANDS=operations`로 따로 켤 수 있다.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#298](https://github.com/crystal23733/search-mine/issues/298) | 공지·점검·스위치 명령과 저장 | [검증](../verification/298-service-commands.md) |
| [#299](https://github.com/crystal23733/search-mine/issues/299) | AdmissionGate·기능 스위치 집행과 service-status | [검증](../verification/299-admission-gate.md) |
| [#300](https://github.com/crystal23733/search-mine/issues/300) | 공지·점검·스위치 명령 API와 콘솔 화면 | [검증](../verification/300-console-service-operations.md) |
| [#301](https://github.com/crystal23733/search-mine/issues/301) | 공지 배너·점검·기능 꺼짐 안내 8언어 | [검증](../verification/301-service-notices-web.md) |

**P5 진행:** 신고 접수와 저장(#306) 뒤에 게임 서버 명령(#307)과 매치 무효(#311)를, 그 뒤에 콘솔(#308)과 게임 웹(#309)을 한다. 매치 무효는 새 종료 사유가 게임 웹까지 바꾸므로 #307에서 나눴다. 신고와 P5 명령은 `LIAR_OPS_COMMANDS=enabled`에서만 열린다.

| 이슈 | 내용 | 상태 |
|---|---|---|
| [#306](https://github.com/crystal23733/search-mine/issues/306) | 플레이어 신고 접수와 저장 | [검증](../verification/306-player-reports.md) |
| [#307](https://github.com/crystal23733/search-mine/issues/307) | 신고 처리·방 닫기·이름 초기화 명령 | [검증](../verification/307-report-room-commands.md) |
| [#311](https://github.com/crystal23733/search-mine/issues/311) | 매치 무효 명령과 운영 조치 무효 표시 | [검증](../verification/311-match-void.md) |
| [#308](https://github.com/crystal23733/search-mine/issues/308) | 신고 큐·방/매치 조치 API와 콘솔 화면 | [검증](../verification/308-report-queue-console.md) |
| [#309](https://github.com/crystal23733/search-mine/issues/309) | 신고 버튼·운영 조치 안내 8언어 | [검증](../verification/309-report-button-notices.md) |

단계 이슈는 설계 기록 병합과 #260 종료 뒤 사용자 구현 지시에 따라 만든다. P3/P5는 8언어 개인정보 처리방침·약관에 제재·신고 처리를 반영하기 전 운영 환경에서 켜지 않는다. 이 기록의 병합은 기능 구현이나 실제 망 분리의 증거가 아니다.

## 운영자 서비스와 관리망 설계 (2026-12-21)

[#258 설계 기록](https://github.com/crystal23733/search-mine/issues/258) · M5 · FR16/NFR01/02/05/07/08 · TS20/28/29/30/31/35. [ADR0111](../adr/0111-operator-network-and-service.md)·[설계22](../design/22-operator-service.md)에 현재 Compose와 Edge(DMZ 역할)·게임·데이터·운영망 목표 구조 및 별도 운영자 웹/API를 정의한다. 문서/다이어그램 검사·리뷰/병합이 설계 출구다.

후속 제품 작업은 설계 PR 병합과 #258 종료 후 구현 지시에 따라 ① 운영자 인증/분리된 최소 DB 권한·감사 ② 내부 조회 API·운영자 웹 ③ 사설 통신 정책·독립 배포 및 실DB/HTTPS/WS 회귀 ④ 실제 장비 검수(#24) 순으로 작은 이슈를 구성한다. 이 기록의 병합은 제품 기능 완료나 물리 망 분리의 증거가 아니다.

## M7 공개·초대 방과2~4인 레이스 (2026-11-21)

사용자의 명시 선택:2~4명 개인전·기존 규칙 유지·첫 완주 즉시 종료·나머지 열린 안전칸 수 순위·무작위 상대 공격. [공식 조사](../research/2026-11-21-multiplayer-room-flows.md)·[설계20](../design/20-multiplayer-rooms.md)·[ADR0110](../adr/0110-multiplayer-rooms-and-rankings.md)·[승인 기록](approval-record.md)을 따른다. 과거1:1/배틀로얄 범위 제외는 이 새 레이스 승인을 제한하지 않으며 탈락제를 새로 추가하지 않는다. 기존 구현/운영 출구와 다인전 구현 예정은 구분한다.

| 이슈 | 단계 / 선행 | 요구·시나리오 | 완료 조건 |
|---|---|---|---|
| [#243](https://github.com/crystal23733/search-mine/issues/243) | M7 상위 | FR17/18·TS37~45 | 아래 하위 모두 병합/종료·실제 통합 출구. 문서만으로 종료하지 않음 |
| [#244](https://github.com/crystal23733/search-mine/issues/244) | 설계 / #241·PR242 | FR01~18/NFR01~08·TS37~45 | 조사/현재 코드 대조·사용자 선택·구체 room/rank/random/권한/복구·추적·검사와 설계 기록 병합 |
| [#245](https://github.com/crystal23733/search-mine/issues/245) | Rust core / #244 | FR02~05/14/15/18·TS40/41/45 | 단일 규칙2~4인·첫 clear 순위·무작위 한명/dedup·원래 source 반사·두 lie·기존 회귀 |
| [#246](https://github.com/crystal23733/search-mine/issues/246) | 방 정책/v2 DTO / #245 | FR07/17·TS37~39/42/43/45 | 공개/초대·revision/ready/start/정원·host/만료·고정 round/같은 방 반복·Rust 생성 타입 |
| [#247](https://github.com/crystal23733/search-mine/issues/247) | 권위 runtime/저장 / #246 | FR01/02/07/14/16~18·TS37~43/45 | 전원 권한과 일괄 입장, 공개·인증 HTTP와 WS, 실DB 저장·복구·삭제·90일 [검증](../verification/247-multiplayer-runtime.md) |
| [#248](https://github.com/crystal23733/search-mine/issues/248) | 8언어 web / #247 | FR07/10~14/17/18·TS37~45 | 방 찾기/생성/초대/준비·다인 보드요약/순위·같은 방 다음 판·OAuth/PWA/광고0 · [검증](../verification/248-multiplayer-rooms-web.md) |
| [#249](https://github.com/crystal23733/search-mine/issues/249) | 실제 통합 출구 / #248 | FR01~18/NFR01~08·TS01~45 |4계정 실DB/HTTPS/WS·PC/mobile·재대결/장애/권리·기존 회귀/전체CI · [검증](../verification/249-multiplayer-integration.md). 성능26·실기기223·사람27 별도 |

[#244 설계](../verification/244-multiplayer-design.md) PR #250, [#245 코어](../verification/245-multiplayer-core.md) PR #251, [#246 방 정책](../verification/246-multiplayer-rooms-policy.md) PR #252, [#247 서버](../verification/247-multiplayer-runtime.md) PR #253, [#248 웹](../verification/248-multiplayer-rooms-web.md) PR #254가 develop에 병합됐다. 기존 실제 OAuth/CMP/기기/운영/사람 검수 이슈는 별도다.

> 기본 브랜치 develop. 작업은 선행 PR 병합/이슈 종료 후 시작하고 사용자 위임에 따라 에이전트 리뷰·검사를 마친 PR을 병합한다.

## #241 설계 정합성 보강 (2026-11-21)

[#241](https://github.com/crystal23733/search-mine/issues/241) · M5 · FR01~16/NFR01~08·TS01~36. #239/PR240과 #235/PR236 병합·종료 및 최신 develop을 확인했다. [초기 대비 설계 변경과 현행 계약](../design/19-design-evolution.md)에서 큰 변경·승인/구현 근거·실제 포트·남은 공개 출구를 연결한다. 아키텍처 OAuth/Google 문서 경계, 광고 태그 준비/요청 분리, 복구 격리·최신 권리 원장·원본 차단을 보강한다. 제품 코드·규칙·승인 JSON·planning 원문은 변경하지 않는다.

현재 실제 검수는 #15/#42·#21/#22/#147·#23~28·#223이 OPEN이며, #83은 CLOSED다. 과거 이슈 문단의 ‘현재/다음/미완료’는 작성 당시 기록으로 보존한다. 최신 운영자 실행 순서는 [출시 체크리스트](launch-checklist.md)를 따른다.

## 개발 실행 문서 보완

[#239](https://github.com/crystal23733/search-mine/issues/239) · M5 · FR16/NFR07 문서 보조: [README](../../README.md#개발-실행)에 macOS zsh·Linux bash·Windows PowerShell 실행, PostgreSQL 시작/중지·migration 환경변수·실DB/인증 E2E, 내부망 바인딩과 도메인 없는 localhost HTTPS 조건을 명시한다. 제품 동작·설계·TS 인수 조건 변경은 없으며 실제 운영 TS28 검증을 대신하지 않는다.

## 2026-11-01 최신 사용자 변경

[ADR0081](../adr/0081-my-info-and-export-removal.md)에 따라 **#176 내 정보 설계→#177 본인 조회 API→#178 화면 전환/파일 다운로드 제거**를 진행한다. #174/PR175는 병합·종료됐다. 기존 동의 export 후속 계획은 현재 동의의 화면 조회/관리로 대체한다. 과거 완료 이슈의 내보내기 인수 조건은 당시 이력이며 새 다운로드 기능 요구가 아니다. 실제 CMP/외부147·83은 별도로 유지한다.

## 마일스톤

| 마일스톤 | 출구 결과 |
|---|---|
| [M0 · 기획·설계·작업 체계](https://github.com/crystal23733/search-mine/milestone/1) | 초기화와 문서·작업 규칙 PR 검토, 사용자 설계 승인 기록. 승인 전 제품 구현 금지. |
| [M1 · 공정한 Rust 코어](https://github.com/crystal23733/search-mine/milestone/2) | 노게스·두 거짓말 간파·규칙·공개 관측 봇·native/WASM 재현. E4 반례0과 성능/채택률 근거. |
| [M2 · 싱글 플레이 웹 경험](https://github.com/crystal23733/search-mine/milestone/3) | Atomic UI·8언어·접근성·로컬 봇/튜토리얼·데일리·오프라인. 첫 가치와 E1/E2 검증. |
| [M3 · 권위 서버와 온라인 대전](https://github.com/crystal23733/search-mine/milestone/4) | 최소 OAuth 계정(Google·Apple·카카오·네이버)·PostgreSQL·WS·매칭/친구방·재접속·데일리 순위·자체 이벤트. 실DB/WS/E2E 통과. |
| [M4 · 동의·광고·다국어 공개 준비](https://github.com/crystal23733/search-mine/milestone/5) | Google 인증 CMP·8언어 정책·실제ads.txt·자동광고/문서 경계·SEO. 동의 거부/실패 무차단. |
| [M5 · 홈서버 운영 검증](https://github.com/crystal23733/search-mine/milestone/6) | Compose·Tunnel·DB 격리·별도 매체 백업·복구/롤백·실측 용량·회선 약관 확인. |
| [M6 · 베타와 현금 손익 검증](https://github.com/crystal23733/search-mine/milestone/7) | 플레이테스트·수치튜닝·NSM·광고 정산/전력 실측. 28일 현금 손익을 평가하고 확장은 사용자 결정. |
| [M7 · 다인전 방과 반복 대전](https://github.com/crystal23733/search-mine/milestone/8) | 공개/초대2~4명·첫 완주 고정 순위·무작위 공격/원래 반사·같은 방 재대결·단일 코어/실DB·WS/8언어·기존 회귀. |

## 이슈

#159 FR10·NFR01/02/05/07/08 · TS18/20/26/30 → [ADR0075](../adr/0075-native-worker-restart-observation.md) → `spikes/` native 재시작 최소 대조·선택적 bounded CI trace → [검증159](../verification/159-native-worker-restart-observation.md). 상위83은 OPEN이다.

#141 NFR01/02/04/05/07/08 · TS15/16/20/21/27/31 → [ADR0074](../adr/0074-native-preparation-build-profile.md) → 공개 tail의 실제 고정8초 생성 Red/Green·코어 dev/test opt1·실제 main/PG/계측 → [검증141](../verification/141-native-preparation-build-profile.md). 최초 관측 실패와 새 검증을 구분한다.

| 작업 | 단계 | 선행 작업 | 요구 / 시나리오 | 인수 조건 |
|---|---|---|---|---|
| [#2 chore: 프로젝트 초기화와 설계 리뷰 준비](https://github.com/crystal23733/search-mine/issues/2) | M0 | 없음 | NFR08 / TS30 | 원문 보존·기존 프로젝트 삭제; 기획21·설계16·ADR8·에이전트 규칙; 링크/Mermaid 검사와 develop 검토 PR |
| [#3 docs: OAuth·최소 정보·디자인 설계 수정과 구현 시작 기록](https://github.com/crystal23733/search-mine/issues/3) | M0 | [#2](https://github.com/crystal23733/search-mine/issues/2) | FR01~16, NFR01~08 / TS01~36 | 사용자의 OAuth/최소 수집/4개 제공자/디자인·개발 지시 반영; 설계18·ADR9·TS36; 승인 근거 기록; 선행 PR과 설계 수정 PR 검증·승인 후 병합 |
| [#4 chore: Rust·pnpm 워크스페이스와 제품 CI 구성](https://github.com/crystal23733/search-mine/issues/4) | M1 | [#3](https://github.com/crystal23733/search-mine/issues/3) | NFR01/05/08 / TS30 | 최신 안정 의존성 버전 인자 없이 추가·lockfile; fmt/clippy/lint/typecheck·단위/실DB/E2E 실행 경로; 공유 타입 생성 검사 |
| [#5 feat(core): 결정론 보드와 노게스 생성·솔버](https://github.com/crystal23733/search-mine/issues/5) | M1 | [#4](https://github.com/crystal23733/search-mine/issues/4) | FR02, NFR04 / TS02/03/27 | 고정 오프닝·seed 버전; 관측 기반 안전 추론과 풀이 증거; 작은 판 전수·10k seed 생성 벤치 |
| [#6 feat(core): 두 거짓말의 안전 간파 증명 검증](https://github.com/crystal23733/search-mine/issues/6) | M1 | [#5](https://github.com/crystal23733/search-mine/issues/5) | FR04 / TS06/07 | 공개 정보만으로 모델·증명 구성; 두 overlay·모호성·timeout fail closed; E4 반례0과 공격 채택률 보고 |
| [#7 feat(core): 게이지·지목·기절·승패 규칙](https://github.com/crystal23733/search-mine/issues/7) | M1 | [#6](https://github.com/crystal23733/search-mine/issues/6) | FR03/04/05/15 / TS04/05/06/08/09/14/27 | 단일 config와 시작 snapshot; 기절/동시입력/종료 경계; 중복 safe·command 효과 방지 |
| [#8 feat(core): 공개 관측으로 동작하는 3단계 봇](https://github.com/crystal23733/search-mine/issues/8) | M1 | [#7](https://github.com/crystal23733/search-mine/issues/7) | FR06 / TS11 | BotPolicy에 숨은 Board 접근 없음; 난이도 간격·지목 지연; 막힌 판에서 추측하지 않음 |
| [#9 feat(core): WASM 브리지와 public 프로토콜 타입 생성](https://github.com/crystal23733/search-mine/issues/9) | M1 | [#8](https://github.com/crystal23733/search-mine/issues/8) | NFR01/02 / TS02/22/30 | wasm-bindgen local 경계; native/WASM fixture 일치; Rust public DTO→TS, secret 타입 제외 |
| [#10 feat(web): Atomic UI·디자인 토큰·8언어 shell](https://github.com/crystal23733/search-mine/issues/10) | M2 | [#9](https://github.com/crystal23733/search-mine/issues/9) | FR11, NFR01/03/06 / TS19/26/36 | Atoms~Pages 경계·DI; en키 계약과8언어 URL; 초기 번들·모션/대비; design_layout 18개·설계18 토큰/모바일/PC 기준 |
| [#11 feat(web): Pixi 보드·터치·키보드 조작](https://github.com/crystal23733/search-mine/issues/11) | M2 | [#10](https://github.com/crystal23733/search-mine/issues/10) | FR03/04/05 / TS04/09/26 | 공개 View만 렌더; pan/zoom/long-press중복 방지; DOM grid와 접근성·fps 측정 |
| [#12 feat(web): 튜토리얼과 로컬 봇 대전](https://github.com/crystal23733/search-mine/issues/12) | M2 | [#11](https://github.com/crystal23733/search-mine/issues/11) | FR06/08 / TS11/13 | 공격/지목 각1회; skip/replay와 초대 유지; 3난이도 local·E1 관찰 준비(실측 #27/M2 출구 조건) |
| [#13 feat(web): UTC 데일리·개인 기록·공유 카드](https://github.com/crystal23733/search-mine/issues/13) | M2 | [#12](https://github.com/crystal23733/search-mine/issues/12) | FR09 / TS17/18 | UTC/버전 재현; 정답·닉네임 없는 공유; 개인/unverified 결과 구분 |
| [#14 feat(web): 오프라인 캐시와 대기 제출 저장](https://github.com/crystal23733/search-mine/issues/14) | M2 | [#13](https://github.com/crystal23733/search-mine/issues/13) | FR10 / TS18 | shell/core/locale/daily cache; 저장소 실패 fallback; 온라인 권위 이관 금지·업데이트 경계 |
| [#15 feat(server): 4개 OAuth 인증과 최소 계정·PostgreSQL 저장 경계](https://github.com/crystal23733/search-mine/issues/15) | M3 | [#14](https://github.com/crystal23733/search-mine/issues/14) | FR01/16, NFR02 / TS01/20/29/31~36 | Google·Apple·카카오·네이버 실제 연동; provider port/adapter; 최소 scope·claim whitelist·비밀번호 없음; 거래 바인딩/JWKS·HttpOnly·CSRF; 명시적 연결·본인 정보 조회·삭제; 파일 다운로드 제거 #177/#178·Apple 암호화 credential/철회; sqlx migration·실DB·E2E |
| [#16 feat(server): 권위 매치 actor와 WebSocket 계약](https://github.com/crystal23733/search-mine/issues/16) | M3 | [#46](https://github.com/crystal23733/search-mine/issues/46) | FR02~05/15 / TS14/20/21/22 | 직렬입력·deadline·공개DTO; frame/rate/capacity; 결과 transaction 1회 |
| [#17 feat(server): 빠른 대전 백필과 친구 방](https://github.com/crystal23733/search-mine/issues/17) | M3 | [#16](https://github.com/crystal23733/search-mine/issues/16) | FR06/07 / TS10/12 | 10초 원자 백필·봇표시; 만료8문자 코드·2seat; cancel/ready/열거제한; OAuth 왕복 초대 코드의 서버 거래 보존·nickname/tutorial 뒤 방 복귀 |
| [#18 feat(server): 재접속·중복 명령·장애 판정](https://github.com/crystal23733/search-mine/issues/18) | M3 | [#17](https://github.com/crystal23733/search-mine/issues/17) | FR14 / TS15/16 | 30초유예·epoch·snapshot; duplicate ack; forfeit/abandon/abort 구분 |
| [#19 feat(server): 데일리 replay 검증과 순위표](https://github.com/crystal23733/search-mine/issues/19) | M3 | [#18](https://github.com/crystal23733/search-mine/issues/18) | FR09/10 / TS17/18 | 유효입력·버전 replay; 첫 완료 unique; online시간/offline완료 순위와 신뢰 표기 |
| [#20 feat(server): 자체 제품 이벤트·보존·삭제](https://github.com/crystal23733/search-mine/issues/20) | M3 | [#19](https://github.com/crystal23733/search-mine/issues/19) | FR16 / TS29 | event_id dedup·동의 purpose 분리; 원시30일/집계13개월; NSM·코호트/삭제 검증 |
| [#21 feat(web): 인증 CMP·8언어 정책·저장소 고지](https://github.com/crystal23733/search-mine/issues/21) | M4 | [#20](https://github.com/crystal23733/search-mine/issues/20) | FR13 / TS24/29 | 사용자 실제 운영자/계정정보; 거부·실패·철회 무광고; 인증CMP검수·실제ads.txt |
| [#22 feat(web): AdSense 자동 광고와 게임 문서 격리](https://github.com/crystal23733/search-mine/issues/22) | M4 | [#21](https://github.com/crystal23733/search-mine/issues/21) | FR12 / TS23/25 | 자동 배치/script port·현재 동의/허용 문서·게임 새문서 경계·실패무차단 |
| [#23 feat(web): locale SEO와 번역·접근성 최종 검수](https://github.com/crystal23733/search-mine/issues/23) | M4 | [#22](https://github.com/crystal23733/search-mine/issues/22) | FR11/13, NFR06 / TS19/26 | 8locale HTML/canonical/hreflang/sitemap; 개인정보화면 noindex; 긴문구/keyboard 수동 검수 |
| [#24 chore(deploy): 홈서버 Compose·Tunnel·운영 runbook](https://github.com/crystal23733/search-mine/issues/24) | M5 | [#23](https://github.com/crystal23733/search-mine/issues/23) | FR16, NFR07 / TS20/28 | host게임/DB포트0·내부망; secret/nonroot·health/drain; 사용자 회선/계정 확인 |
| [#25 chore(ops): PostgreSQL 백업·복구·롤백 훈련](https://github.com/crystal23733/search-mine/issues/25) | M5 | [#24](https://github.com/crystal23733/search-mine/issues/24) | FR16, NFR07 / TS28 | 별도매체 암호화 dump/checksum; 빈 DB복구·이전image호환; 실측 RPO/RTO |
| [#26 test(perf): 미니 PC 부하·번들·글로벌 지연 측정](https://github.com/crystal23733/search-mine/issues/26) | M5 | [#25](https://github.com/crystal23733/search-mine/issues/25) | NFR03/04/07 / TS21/27 | 실사양·k6 실제매치/공격; admission측정안정치70%; 초기/게임/WASM·RTT별도 |
| [#27 chore(product): 플레이테스트·공정성·튜닝 평가](https://github.com/crystal23733/search-mine/issues/27) | M6 | [#26](https://github.com/crystal23733/search-mine/issues/26) | FR15/16 / TS07/13/27 | E1/E2 모집·원자료/표본; 수치수정은설계먼저; NSM·재대결·공정성 출구평가 |
| [#28 chore(product): 28일 광고 현금 손익과 성장 평가](https://github.com/crystal23733/search-mine/issues/28) | M6 | [#27](https://github.com/crystal23733/search-mine/issues/27) | FR12/16 / TS23/29 | 전력·도메인·정산실측; 동의/광고코호트 편향; E5·확장여부 사용자 결정 |
| [#42 chore(auth): 실제 OAuth 등록·키·최소 권한 실계정 검수](https://github.com/crystal23733/search-mine/issues/42) | M3 | 외부 입력 | FR01/16, NFR01/02 / TS01/20/29/31~36 | 등록 도메인·네 제공자 키·최소 권한·실계정 로그인/연결/삭제 검수; 비밀값 공개 금지 |
| [#43 feat(auth): 최소 계정·인증 거래·세션·PostgreSQL 기반](https://github.com/crystal23733/search-mine/issues/43) | M3 | [#14](https://github.com/crystal23733/search-mine/issues/14) | FR01/16, NFR01/02 / TS01/20/29/31~36 | 최소 도메인·HMAC/AEAD·5분 거래 원자 소비·세션 회전/철회·별도 migration·실DB 검증 |
| [#44 feat(auth): 네 OAuth 어댑터와 인증 HTTP 경계](https://github.com/crystal23733/search-mine/issues/44) | M3 | [#43](https://github.com/crystal23733/search-mine/issues/43) | FR01/16, NFR01/02 / TS01/20/29/31~36 | 네 최소 제공자·JWT/JWKS·bootstrap/start/callback/session·Origin/CSRF·HTTP 계약 |
| [#45 feat(auth): 명시적 연결·계정 권리·Apple 철회](https://github.com/crystal23733/search-mine/issues/45) | M3 | [#44](https://github.com/crystal23733/search-mine/issues/44) | FR01/16, NFR01/02 / TS01/20/29/31~36 | 최근 재인증·연결/충돌/마지막 수단·export/delete·Apple 암호 credential/알림/철회 |
| [#46 feat(web): 네 OAuth 로그인·최소 계정 관리 화면](https://github.com/crystal23733/search-mine/issues/46) | M3 | [#45](https://github.com/crystal23733/search-mine/issues/45) | FR01/16, NFR01/02 / TS01/20/29/31~36 | 8언어 Atomic 로그인/계정·무계정 유지·secret 저장 금지·세션 revision·PC/mobile E2E |

#15는 상위 출시 검수이며 #43→44→45→46을 순차 병합한다. #42 실제 검수 전 상위 이슈는 열어둔다. #16 구현 선행은 #46이다. [ADR0019](../adr/0019-auth-foundation-and-delivery.md).

사용자가 전체 작업의 리뷰·검사·병합·순차 진행을 위임했다. M0 #29→#30 병합 후 #4부터 TDD 구현한다. 외부 키가 없는 #15 실계정 검수는 후속 사용자 입력 이슈에 남기고 계약 테스트를 포함한 구현과 이후 작업을 계속한다. 실제 인증/검수 완료를 가장하지 않는다.

백로그 데이터의 원천은 [backlog.json](backlog.json)이다. 변경 때 GitHub 이슈 제목·인수 조건과 함께 갱신한다.

#72/PR73은 develop1b619ec2에 병합·종료했고 상위17의 통합 출구도 완료·종료했다. CI18 DB26·138unit/75browser·6checks를 통과했다. 다음 [#74 재접속 입력 순번 복구](https://github.com/crystal23733/search-mine/issues/74)는 [ADR0035](../adr/0035-reconnect-command-cursor.md)의 본인 cursor·새 epoch cached ACK와 실제 WS/HTTPS reload를 연결한다. 자동 backoff·grace 공개 상태/재전송·영속 서버 재시작 복구는 상위18의 후속 하위 작업이다.

#70은 PR71/develop37914fd5에 병합·종료했다. CI18 DB26·웹128unit/72browser와6checks를 통과했다. [#72 친구 방·초대·준비·온라인 화면](https://github.com/crystal23733/search-mine/issues/72)은 [ADR0034](../adr/0034-friends-room-ui.md)의8문자/명시 참가·현재 방/ready/취소·공유·8언어와 실제 SQL/HTTPS/WS 출구를 연결했다.

#68은 PR69/develop4686ceb4에 병합·종료했다. [#70 빠른 대전과 실제 온라인 보드·결과](https://github.com/crystal23733/search-mine/issues/70)는 [ADR0033](../adr/0033-online-quick-match-ui.md)의 세션 HTTP/WS·닫힌 공개 DTO·3난이도/취소·8언어·실제 SQL/WS/HTTPS를 연결했다.

#66은 PR67/developf5f9dd26에 병합·종료했다. 다음 [#68 세션 인증 요청 포트](https://github.com/crystal23733/search-mine/issues/68)는 전/후 bootstrap·fresh CSRF와 account/session/generation을 연결하고 안정된 조회의 working/revision을 보존한다. [ADR0032](../adr/0032-session-bound-web-requests.md). 로비/온라인 화면·재접속과 상위17의 통합 출구는 후속이다.

#16은 PR51/develop951dff11에 병합·종료했다. 상위 #17은 [#52 원자 큐·방 정책](https://github.com/crystal23733/search-mine/issues/52)부터 순차 검토·병합하며, 이후 비공개 보드/봇 실행과 인증 전송/OAuth 초대·화면의 별도 하위 작업을 연결한다. #17의 통합 출구는 모든 하위 작업이 완료될 때 닫는다. [ADR0024](../adr/0024-atomic-lobby-and-online-composition.md).

#52는 PR53/develop16b7495d에 병합·종료했다. 다음 [#54 검증된 비공개 보드 공급](https://github.com/crystal23733/search-mine/issues/54)은 source port/풀을 구현하며 실제 매치 조립·온라인 봇·인증 전송/초대/화면은 후속 #17 하위 작업이다. [ADR0025](../adr/0025-bounded-private-certified-board-pool.md).

#54는 PR55/develop8d2d08e에 병합·종료했다. 다음 [#56 공개 관측 온라인 봇 actor](https://github.com/crystal23733/search-mine/issues/56)은 독립 행동 RNG·bounded blocking·기존 serial actor를 연결한다. [ADR0026](../adr/0026-public-observation-online-bot-driver.md). 실제 reservation→registry 조립·인증 전송/초대/화면은 다음 하위 작업이며 상위17은 OPEN이다.

#56은 PR57/develop8dc226b에 병합·종료했다. 다음 [#58 실제 매치 조립](https://github.com/crystal23733/search-mine/issues/58)은 core prepare/start와 bounded LobbyService를 연결한다. [ADR0027](../adr/0027-atomic-lobby-match-composition.md). 인증 전송·OAuth invite·화면/main은 후속이며 상위17은 OPEN이다.

#58은 PR59/develop0a9eb49에 병합·종료했다. 다음 [#60 세션 수명과 원자 로비 입장](https://github.com/crystal23733/search-mine/issues/60)은 별도 공유 lease·합성 철회 barrier·준비 완료 시 두 사람의 권한을 연결한다. [ADR0028](../adr/0028-session-bound-lobby-admission.md). 최초 WS 연결 수명·공개 HTTP/main·OAuth invite·8언어 화면은 이어지는 하위 작업이며 상위17은 OPEN이다.

#60은 PR61/develop904de85에 병합·종료했다. 다음 [#62 배정 후 최초 게임 연결](https://github.com/crystal23733/search-mine/issues/62)은 초기 lease를 actor로 넘기고 시작 기한의 미연결/철회를 취소한다. [ADR0029](../adr/0029-initial-match-connection-lifecycle.md). 공개 HTTP/main·OAuth invite·8언어 화면의 실제 통합 출구는 후속이며 상위17은 OPEN이다.

#62는 PR63/developba91e66에 병합·종료했다. 다음 [#64 인증 로비 HTTP와 실행 구성](https://github.com/crystal23733/search-mine/issues/64)은 Rust→TS·Origin/CSRF·bounded read/rate·persistent 철회와 main을 연결한다. [ADR0030](../adr/0030-authenticated-lobby-http-runtime.md). OAuth 초대·8언어 로비/온라인 화면은 후속이며 상위17은 OPEN이다.

#74는 PR75/develope27f9226에 병합·종료했다. CI 실제 PG18.6 DB26·웹141unit/77browser·최신6checks가 통과했다. 이전 offline-mobile 두 탭 update 실패는 원인 미확정으로 PR75에 보존했고 테스트 진단을 추가했다. 다음 [#76 상대 연결 유예와 화면](https://github.com/crystal23733/search-mine/issues/76)은 [ADR0036](../adr/0036-opponent-reconnect-grace.md)의 Rust 공개 상태와8언어 표시를 연결한다. 자동 backoff/미확인 명령·영속 재시작/결과 재조회와 상위18은 후속이다.

#76/PR77은 developc25181e3에 병합·종료했다. CI PG18.6 DB26·143unit/79browser(재시도0)·최신6checks를 통과했다. 다음 [#78 비권위 세션 복구 후보](https://github.com/crystal23733/search-mine/issues/78)는 [ADR0037](../adr/0037-session-recovery-candidate.md)의 권한 차단/메모리 후보/동일 세션 fresh proof·단조 기한을 연결한다. 자동 WS backoff/명령 재전송·영속 재시작/결과 조회와 상위18은 후속이다.

#80/PR81은 developc0fa4875에 병합·종료했다. CI PG18.6 DB26·176unit·browser84pass+기존offline1flaky와 최신6checks SUCCESS를 확인했다. [#85 업데이트 진단 보존](https://github.com/crystal23733/search-mine/issues/85) → [#84 로컬 단위 테스트 준비/DOM 조회](https://github.com/crystal23733/search-mine/issues/84) → [#82 인증된 개인 결과 조회](https://github.com/crystal23733/search-mine/issues/82) 순으로 진행한다. 원인 미확정 #83은 OPEN이며 #85의 CI 자료로 분석한다. #84/#82는 원인 분석과 독립적이다. timeout/retry를 완화하지 않는다. 상위18과 영속 재시작 출구는 아직 OPEN이다.

#85/PR86은 developa7c3099에 병합·종료했다. 최종 CI PG18.6 DB26·176unit/85browser 재시도0·최신6checks 통과와 실패/성공 artifact의 실제 보존을 확인했다. #84는 [테스트 설계](../design/14-testing-strategy.md)의 순수 port Node/DOM jsdom 분리·독립 행동/정상 poll 관측으로 진행한다. 로컬 실제 결과와 미확인 환경 원인은 [검증84](../verification/84-unit-arrangement-observation.md)에 구분한다. #82는 #84 병합·종료 후 시작하며 #83은 열어 둔다.

#84/PR87은 develop2db4ac7에 병합·종료했다. 최종CI181unit15.37초/line87.52%·85browser4.9분/재시도0·PG18.6 DB26·최신6checks를 확인했다. #82는 [ADR0039](../adr/0039-authenticated-personal-result-read.md)의 actor 독립 본인 최소 결과·저장 hash·90일 조회·별도 철회 권위·단일2초/동시/rate를 구현한다. 실행 근거는 [검증82](../verification/82-authenticated-personal-result-read.md)에 기록한다. 웹 소비/영속 journal/재시작은 후속18이며 #83 원인은 미확정이다.

#82/PR88은 develop cdd700e에 병합·종료했다. CI PG18.6 DB30·181unit/85browser 재시도0·Result100%/전체92.77%를 확인했다. 다음 [#89 본인 저장 결과 웹 확인](https://github.com/crystal23733/search-mine/issues/89)은 [ADR0040](../adr/0040-personal-result-web.md)의 현재 메모리 match/strict 최소 DTO·전후 인증·취소/WS 우선·8언어와 actual PG/HTTPS를 구현한다. 영속 journal/재시작 복구18과 원인 미확정83은 별도다.

#91 auth-recovery-observation: 선행89/PR90병합·종료 후 실제HTTPS 철회 응답의 관측 수명을 안정화한다. [ADR0041](../adr/0041-auth-recovery-response-observation.md)/[검증91](../verification/91-auth-recovery-observation.md). 미확인 통계/journal/startup abort는 후속18,83원인미확정OPEN.

#91/PR92은 develop8347efa에 병합·종료했다. 다음 [#93 미확인 통계 계약](https://github.com/crystal23733/search-mine/issues/93)은 [ADR0042](../adr/0042-unknown-result-details.md)의 명시 null·DB/HTTP/8언어 화면을 연결한다. 실제 영속 journal/startup abort·새로고침 발견과 상위18은 후속이며 #83/42/26/27 출구는 별도다.

#93/PR94은 develope5493be에 병합·종료했다. CI89passed+1flaky의 기존 known 결과 본문 관측은 다음 [#95](https://github.com/crystal23733/search-mine/issues/95)가 [ADR0043](../adr/0043-result-response-observation.md)에 따라 수정한다. 제품 결과 계약은 통과했으며 실제 영속 소유 연결/journal/startup/processkill·새로고침 발견과 상위18은 후속이다.

#95/PR96은 developfd29c11에 병합·종료했다. 다음 [#97](https://github.com/crystal23733/search-mine/issues/97)은 [ADR0044](../adr/0044-online-storage-owner.md)의 단일 저장 소유 연결을 구현한다. active journal/admission·startup abort/OS kill-restart·새로고침 발견은 후속 #18이다.

#97/PR98은 developecb6f21에 병합·종료했다. 다음 [#99](https://github.com/crystal23733/search-mine/issues/99)는 [ADR0045](../adr/0045-result-retention-anchor.md)의 보존 기준을 분리한다. journal/admission/startup abort·실제 OS kill-restart 결과 복구·새로고침 발견은 후속 #18이다.

#99/PR100은 developbd1f48fe에 병합·종료됐다. 다음 [#101](https://github.com/crystal23733/search-mine/issues/101)은 [ADR0046](../adr/0046-active-match-journal.md)의 typed 영속 active journal 저장 foundation이다. 공개 비동기 admission/main/fixture 활성화·실제 OS kill-restart 및 본인 결과 발견은 후속18이며 storage 테스트를 통합 완료로 계산하지 않는다.


#101/PR102는 develop e5b3062에 병합·종료했다. 다음 [#103](https://github.com/crystal23733/search-mine/issues/103)은 [ADR0047](../adr/0047-durable-lobby-admission.md)의 실제 async admission/receipt·동일 typed main/HTTPS·OS kill/restart를 연결한다. full reload 결과 발견과 상위18은 후속이다.


#103/PR104는 develop9eeb36c에병합·종료됐다. 다음 [#105](https://github.com/crystal23733/search-mine/issues/105)는 [ADR0048](../adr/0048-latest-personal-result.md)의 ID없는본인최신결과조회/고정8언어화면·실제OSrestart fresh browser를연결한다. 상위18은통합출구감사전OPEN이다.


#105/PR106은 develop1f840bf에 병합·종료했다. 다음 [#107](https://github.com/crystal23733/search-mine/issues/107)은 [ADR0049](../adr/0049-reconnect-integration-exit.md)의 양쪽 실제 WS 종료/SQL/fresh latest 출구와 상위18 조건/하위종료를 감사한다. 병합·종료 후 충족된18만 종료하며83/외부42·26·27/물리삭제25는 별도다.


#107/PR108 develop6a2be6d(2026-10-11T04:21:38Z) 병합·107 CLOSED04:21:40Z·상위18 CLOSED04:21:56Z를 확인했다. 최신head2beb0e3 CI96browser6.0분재시도0·211unit/PG18.6 61/서버92.97%·최신6checks PASS. 다음 [#109](https://github.com/crystal23733/search-mine/issues/109)는 [ADR0050](../adr/0050-bounded-native-daily-replay.md)의 native bounded daily verifier다. 실제PG 첫 유효 완료→HTTP timing/순위→명시 제출/8언어 UI를 순차 연결하고 상위19는 전체출구 전 OPEN이다.83/외부42·26·27/물리삭제25별도.


#112 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0052](../adr/0052-daily-first-completion-store.md) → immutable accepted publication/worker payload binding·실제PG 첫 완료/attempt·권한/삭제·7일/90일/동시성 → [검증112](../verification/112-daily-first-completion-store.md). HTTP/timing/순위/rights export/UI는 다음 필수 하위다.


#114 FR01/09/10/16·NFR01/02/05/07·TS17/18/20/29/31/34/35/36 → [ADR0053](../adr/0053-personal-game-data-export.md) → 본인 game export bounded pages/raw·기존 auth transaction/fresh proof·삭제/만료/CPU 수명·명시 다운로드 → [검증114](../verification/114-personal-game-data-export.md). 공식 데일리 수집/timing/순위는 다음 하위다.


#114/PR115는 develop04fe9d1에 병합·114 CLOSED를 확인했다. 실제 CI PG18.6 83/26.69초·instrumented83/25.82초·Privacy100%/서버93.31%·220unit/98browser(6.1분/재시도0)다. 다음 [#116 인증 데일리 HTTP](https://github.com/crystal23733/search-mine/issues/116)는 ADR0054의 definition/submit/own·verified_completion·현재 세션 장벽을 구현한다. ticket/heartbeat/두 순위/명시 UI는 다음19 하위이며 상위는 OPEN이다.


#116/PR117 developc56832b 병합·116 CLOSED(2026-10-11T11:40:13Z) 확인. CI PG18.6 85/25.06초·instrumented85/26.92초·Daily99.16%/서버93.33%·220unit, browser98첫통과+기존83PC/mobile2flaky(6.4분)이며 trace/probes 보존·83 OPEN이다. 다음 [#118](https://github.com/crystal23733/search-mine/issues/118)은 [ADR0055](../adr/0055-bounded-daily-time-authority.md)의 bounded ticket/heartbeat 시간 권위 foundation이다. 공개 수집 전에 rights export/영속화/인증 HTTP를 후속 순차 연결하며 두 순위·8언어 명시 UI/대기·상위19는 OPEN이다.


#120 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0056](../adr/0056-daily-time-persistence-and-export.md) → rights-first nullable time/실PG sealed first completion·불변/본인export → [검증120](../verification/120-daily-time-persistence-and-export.md). 공개 시간HTTP·두 순위/UI·상위19는 후속이다.


#122 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0057](../adr/0057-authenticated-daily-timing-http.md) → 인증 start/heartbeat/submit-timed·same authority/reap/current proof/실PG → [검증122](../verification/122-authenticated-daily-timing-http.md). 순위/UI/상위19는 후속이다.


#122/PR123 develop1414cda 병합·#122 CLOSED 확인. 다음 [#124 두 순위 조회](https://github.com/crystal23733/search-mine/issues/124)는 [ADR0058](../adr/0058-public-daily-rankings.md)에 따라 구현한다. 공식 웹/대기·상위19는 후속이다.


#126 FR09/10·NFR01/02/05/07/08·TS17/18/21/31/35/36 → [ADR0059](../adr/0059-accepted-daily-core-initialization.md) → accepted snapshot Native/WASM/worker·Rust 단일 규칙·strict16KiB/no fallback·golden parity → [검증126](../verification/126-accepted-daily-core-initialization.md). 공식 웹/대기·상위19 통합은 후속이다.


#126/PR127 developa5dbdec 병합·126 CLOSED 확인. 다음 [#128](https://github.com/crystal23733/search-mine/issues/128)은 [ADR0060](../adr/0060-daily-client-and-explicit-pending.md)의 daily client와 설정의 명시적 대기 제출이다. 기존 설정에 버튼/확인 창은 없으므로 함께 구현한다. 공식 시작/순위 UI·상위19는 후속이다.


#130 FR09/10/11·NFR01/02/05/06/08·TS17/18/19/20/21/26/36 → [ADR0061](../adr/0061-daily-rankings-ui.md) → 공개 두 순위 lazy 화면/무쿠키·UTC 새로고침·역순/취소/offline·미발행/빈/실패 구분·8언어 semantic table/긴 nickname → [검증130](../verification/130-daily-rankings-ui.md). 공식 시작/controller·본인 receipt/공유·상위19는 후속이다.


#132 FR01/09/10/11/16·NFR01/02/05/06/07/08·TS17/18/19/20/21/22/26/29/31/35/36 → [ADR0062](../adr/0062-official-daily-flow.md) → 명시 공식 시작/accepted WASM·단일 heartbeat/owner 수명·unverified 후보 선보존/같은 attempt 재시도·본인 receipt/두 시간 신뢰·allowlist 공유/8언어 → [검증132](../verification/132-official-daily-flow.md). 실제 OAuth/운영/사람 검증과 상위19 전체 출구는 별도다.


#132/PR133 develop0d25f9f 병합·132 CLOSED(2026-10-13T14:59:58Z), 상위19 CLOSED15:02:05Z와 필수12개 하위 종료·실제통합 출구를 확인했다. 다음 #20 첫 하위 [#134](https://github.com/crystal23733/search-mine/issues/134)는 [ADR0063](../adr/0063-event-domain-contracts.md)의 이벤트 목적/보존/NSM·D7 도메인 계약이다. 실제 PG 수집·retention/본인 권리·운영 producer는 후속 필수 작업이며 #20은 OPEN이다.


#134/PR135 develop0155012 병합·134 CLOSED 확인. 다음 [#136](https://github.com/crystal23733/search-mine/issues/136)은 [ADR0064](../adr/0064-essential-event-store-and-rights.md)의 필수 이벤트 PostgreSQL 저장·본인 권리다. 자동producer·물리retention/집계는 필수후속이며 상위20은 OPEN이다.

#136/PR137 develop3a1e0be 병합·136 CLOSED 확인. 다음 [#138](https://github.com/crystal23733/search-mine/issues/138)은 [ADR0065](../adr/0065-atomic-essential-event-producers.md)의 원본 transaction 내 자동 essential producer다. 물리retention·first-normal/집계·운영조회와 상위20 통합 감사는 필수 후속이다.

#138/PR139 develop3d53a20 병합·138 CLOSED 확인. 다음 [#140](https://github.com/crystal23733/search-mine/issues/140)은 [ADR0066](../adr/0066-bounded-raw-event-retention.md)의 원시30일 물리 보존이다. first-normal/anonymous metrics/calendar13개월/운영조회·상위20 감사는필수후속이며미확정main준비는141이다.

#143 · M3 · authoritative-metric-snapshots · 선행 raw-event-retention(#140) → ADR0067/TS29/권위 first·NSM/D7 snapshot. 익명 보존과운영은다음순차하위다.

#145 · M3 · anonymous-metrics-retention · 선행 authoritative-metric-snapshots143 → ADR0068/익명13개월/운영·상위20 인수 감사.


#148 NFR01/02/05/07/08 · TS15/16/20/21/31 → [ADR0069](../adr/0069-main-preparation-diagnostics.md) → 실제 child별 고유 로그·단조 단계/실패 상태·재시작 보존 → [검증148](../verification/148-main-preparation-diagnostics.md). 상위141의 미확정 준비 원인과 진단 보존을 구분한다.


#150 FR01/10/11/13·NFR01/02/06/07/08·TS18/19/24/26/31/35/36 → [ADR0070](../adr/0070-technical-storage-notice.md) → 읽기 전용8언어 실제 저장소/쿠키·footer/route/dialog·유지/삭제/메모리 대체 → [검증150](../verification/150-technical-storage-notice.md). 실제 CMP/전체 정책/외부147·상위21과83/141은 별도다.


#152 FR11/13·NFR01/02/06/07/08·TS19/24/26/29/31/36 → [ADR0071](../adr/0071-purpose-consent-port.md) → 목적별 닫힌 current CMP port/재열기수명·8언어설정·실행앱미설정차단 → [검증152](../verification/152-purpose-consent-port.md). 실제CMP/계정탭/서버동의·선택수집/외부147·상위21은후속이다.


#154 FR10·NFR01/02/05/07/08·TS18/20/26 → [ADR0072](../adr/0072-offline-fetch-diagnostics.md) → fixture 전용 respondWith/handled 독립 수명·원본 Promise/stream/반환/예외 보존·닫힌 진단 → [검증154](../verification/154-offline-fetch-diagnostics.md). 제품 원인 #83은 별도 OPEN이다.


#156 FR01/10/11/13·NFR01/02/05/06/07/08·TS18/19/20/24/26/29/31/35/36 → [ADR0073](../adr/0073-consent-context-and-expiry.md) → 메모리 현재 context/revision/만료·계정탭/복원 취소·시계/타이머 정리 → [검증156](../verification/156-consent-context-and-expiry.md). 실제 CMP/서버 proof/선택 수집·외부147/상위21은 후속이다.

#159/PR160은 developd43b91e에 병합·CLOSED했다. 다음 [#161 링크 입력 Warm Up 재현](https://github.com/crystal23733/search-mine/issues/161)은 [ADR0076](../adr/0076-pointer-warmup-reproduction.md)에 따라 앱 없는 일반 입력과 강제 시작을 구분해 보존한다. 자연 실패4건과 입력 prototype8건의 old재시작 근거가 있으며 제품 수정 #83은 OPEN이다.

#161/PR162는 developbe4096c에 병합·CLOSED했다. 최신 사용자 요청의 [#163 초보자 튜토리얼 기초](https://github.com/crystal23733/search-mine/issues/163)는 완료된 #12의 독립 M2 보완이며 [ADR0077](../adr/0077-beginner-tutorial-basics.md)을 따른다. 숫자/깃발/모드의8언어 설명과 학습 수명을 검증한다. #27의 사람 이해/재미와 #83의 제품 복구, 실제 OAuth42/CMP147·운영은 별도 미완료다.


#165 [Yarn 전환](https://github.com/crystal23733/search-mine/issues/165)은 2026-10-18 사용자 지시의 독립 M3 도구 변경이다. 선행 #4·#163/PR164 병합·CLOSED 뒤 [ADR0078](../adr/0078-yarn-workspace.md)에 따라 workspaces·기존 선언 패치/빌드 허용·immutable 설치·실제 전체 실행 경로와 CI를 검증한다. 과거 pnpm 실행 기록과 #83·실제 외부/운영 출구는 별도로 유지한다.


[#167 첫 행동 안내·한국어 개선](https://github.com/crystal23733/search-mine/issues/167)은 #163 종료 뒤 사용자의 실제 화면 피드백을 반영한다. [ADR0079](../adr/0079-action-first-tutorial.md)의 FR08/11·TS13/18/19/20/26/30에 따라 과제/버튼 우선·좌표 강조·한국어와8언어 위치 안내를 검증한다. 실제 사람의 이해는 #27과 구분한다.


#168/PR170은 최신 WASM CLI와 관련 lock/생성 선언의 정합성을 별도 검증해 develop a674fc8에 병합·CLOSED를 확인했다. #167의 사용자 화면 수정은 별도 PR로 검증하며 사용자의 Windows lock 참조 변경은 로컬에 보존한다.


#174 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0080](../adr/0080-session-consent-authority.md) → 서버 검증 port/현재 세션·서버 revision CAS/목적별 철회·원자 권한/2초·실PG/삭제 cascade → [검증174](../verification/174-session-consent-authority.md). 현재 동의 조회는177/178에서 연결하며 파일 제공은 제거한다. 실제 CMP/선택 이벤트 저장·상위21과83은 별도 미완료다.


#176 설계 변경 · FR01/09/11/13/16 · NFR01/02/05/06/08 · TS17~22/24/26/29/34~36 → [ADR0081](../adr/0081-my-info-and-export-removal.md) → [설계 검토176](../verification/176-my-info-design.md) → #177 조회 API→#178 내 정보/파일 다운로드 제거. 현재 코드의 제거 완료는 #178에서 검증한다.


#177 FR01/09/11/13/16·NFR01/02/05/07/08·TS17/19/20/21/22/24/29/34/35/36 → [ADR0082](../adr/0082-self-only-me-read-api.md) → 본인overview/history·90일/전체요약/20개·현재동의view·권한/철회/2초/실PG → [검증177](../verification/177-my-info-read-api.md). 화면과파일제거는178이다.


#178 FR01/09/11/13/16 · NFR01/02/05/06/07/08 · TS17~22/24/26/29/34~36 → [ADR0083](../adr/0083-my-info-client-and-export-removal.md) → 내 정보4화면·공통 기기 설정·game/self 인증 scope·메모리/취소·파일 UI/DTO/3 API 제거 → [검증178](../verification/178-my-info-pages.md).


#182 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0084](../adr/0084-bounded-consent-control-http.md) → 현재 cookie 세션의 동의 조회/서버 CAS 재검증·목적별/전체 철회 HTTP·기본 verifier 차단 → [검증182](../verification/182-consent-control-http.md). 선택 이벤트 at-write·실제 CMP/외부147·상위21은 후속이다.


#184 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0085](../adr/0085-atomic-optional-event-storage.md) → 현재 세션/목적/revision의 같은 transaction 저장·별도 탭 상관키·불변 재시도·선택 raw30일/보존 → [검증184](../verification/184-optional-event-storage.md). 실제 CMP/공개 collector·외부147·상위21은 후속이다.


#186 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0086](../adr/0086-consent-operation-deadline.md) → 동의 HTTP/전후세션/검증IO/두transaction의 동일 deadline·실제 backend 종료·공통 PG 기한 → [검증186](../verification/186-consent-operation-deadline.md). 실제 CMP/수집기·상위21/외부147·83은 후속이다.


#188 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0087](../adr/0087-optional-event-http.md) → 폐쇄 단건/최소receipt·현재세션/같은transaction동의·원래기한/실제backend·실HTTPS → [검증188](../verification/188-optional-event-http.md). 실제CMP/브라우저자동수집·외부147·상위21/83은 후속이다.


#190 FR01/11/13/16·NFR01/02/05/06/07/08·TS19/20/21/22/24/26/29/31/35/36 → [ADR0088](../adr/0088-consent-and-event-client.md) → 현재self동의제어/화면·현재목적교집합/직전서버확인·단건취소/landing·Rust목적원천 → [검증190](../verification/190-consent-and-event-client.md). 실제CMP/광고·외부147/42·상위21/83은 후속이다.


#192 FR10/11·NFR01/02/05/06/07/08·TS18/19/20/26/30/31 → [ADR0089](../adr/0089-error-document-pages.md) → 명시403/404·고정locale복귀/검색제외·공통문서분류/dev-preview실HTTP → [검증192](../verification/192-error-pages.md). 운영origin24·admin/외부147/42·상위21/83은 후속이다.


#194 FR12/13·NFR01/02/05/07/08·TS23/24/25 → [ADR0090](../adr/0090-ad-request-policy.md) → Rust 화면/빈도·양쪽 제한/예약 계획·폐쇄 JSON/생성 TS·native/WASM → [검증194](../verification/194-ad-request-policy.md). 실제 잠금/저장·화면/SDK·상위22/21/147은 후속이다.


#196 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 사용자 자동광고 승인·3판/H5 대체·script port/공개문서/현재목적/게임 새문서 경계 → [검증196](../verification/196-auto-ads-design.md). 제품 구현과 실제 CMP/운영147·상위22/21은 후속이다.


#199 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 자동광고 script port/현재권한·공개/보호문서 경계·기본0/실제root·194미사용제거 → [검증199](../verification/199-auto-ads-runtime.md). 실제 CMP/Google운영147·상위22/21·83/198은 별도다.


#198 FR01/16·NFR01/02/05/08·TS20/29/34/35 → [ADR0092](../adr/0092-auth-bootstrap-cookie-ownership.md) → bootstrap의세션cookie쓰기분리/실제cookieCSRF·이전조회/재인증경합·새문서/명시삭제 → [검증198](../verification/198-auth-bootstrap-cookie-ownership.md). 원격단일원인/실제제공자42·83과구분한다.


#202 FR11/13·NFR01/02/05/06/08·TS18/19/20/26/30/31 → [ADR0093](../adr/0093-public-locale-documents.md) → 공개24HTML/설정origin·canonical/hreflang/sitemap·private noindex/SPA head → [검증202](../verification/202-public-locale-seo.md). 실제도메인/정책/번역 최종검수·상위23/147/24와83은 별도다.


#204 FR08/11/12/13·NFR01/02/05/06/08·TS13/18/19/20/23/26/30/31 → [ADR0094](../adr/0094-tutorial-guide-document.md) → 공개learn/학습쓰기0·명시고정locale시작/게임분리·32HTML/광고0 → [검증204](../verification/204-tutorial-guide-document.md). 실제색인/정책/전문번역·사람검수/83은별도다.


#206 FR16·NFR01/02/05/07/08·TS20/21/28/31/35/36 → [ADR0095](../adr/0095-normal-shutdown-signals.md) → UnixSIGTERM/SIGINT 정상종료·private factory/child검증·fatal불변 → [검증206](../verification/206-normal-shutdown-signals.md). 활성게임drain/실제Docker·호스트24/83은별도다.


#208 FR03/06/07/14/16·NFR01/02/05/07/08·TS15/16/20/21/28/31/35/36 → [ADR0096](../adr/0096-online-shutdown-drain.md) → 정상신호 후 새매칭 차단·기존 판/재접속/저장 drain·ready503·bounded 실패종료 → [검증208](../verification/208-online-shutdown-drain.md). 실제Docker/호스트24·백업25/성능26/83은별도다.


#211 FR01/10/11/14/16·NFR01/02/05/07/08·TS15/16/18/19/20/21/26/28/31/35/36 → [ADR0097](../adr/0097-isolated-container-deployment.md) → locked source 이미지·파일secret/nonroot·공개포트0·nginx32locale/오류·API/WS·정상stop → [검증211](../verification/211-isolated-container-deployment.md). 실제계정/호스트24·백업25/성능26/83은별도다.

#213 FR16·NFR02/05/07/08·TS28/29/31/35 → [ADR0098](../adr/0098-encrypted-backup-verification.md) → 스트리밍 age/custom dump·원래28일/손상검사·격리 빈DB 복원 → [검증213](../verification/213-encrypted-backup-verification.md). 실제 서비스 복구/최신 삭제 기록/이전 release/별도 매체/RPO·RTO는 #25 후속이다.

#215 FR01/09/14/16·NFR01/02/05/07/08·TS15/16/17/18/20/21/28/29/31/35 → [ADR0099](../adr/0099-source-retention.md) → 원래7일/90일 source 정리·동일transaction coverage 보정·bounded maintenance → [검증215](../verification/215-source-retention.md). 실제 서비스 복구/최신 삭제 기록/별도 매체/RPO·RTO는 #25 후속이다.

#217 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0100](../adr/0100-recovery-quarantine.md) → 복구 gate 기본차단·최소 권리 원장 재적용/세션무효화·quarantine 유지 → [검증217](../verification/217-recovery-quarantine.md). 최신 원장 독립 내구·완전성/release와 실제 매체/RPO·RTO는 #25 후속이다.

#219 FR01/09/10/11/16·NFR01/02/03/05/06/07/08·TS17/18/19/20/24/26/30/36 → [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md): 웹내 전적/설정/랭킹·PNG 다운로드 제거, 선택적 PWA manifest/아이콘·8언어 user-gesture 설치·메뉴 안내/실행 상태·같은 SW/권한 경계. 설계 병합 뒤 제품 구현, 실제 OS 설치/외부 origin과 #83은 별도다.

#221 FR01/09/10/11/16·NFR01/02/03/05/06/07/08·TS17/18/19/20/24/26/30/36 → [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md) → InstallPort/8언어 설정·one-shot gesture/상태·manifest/PNG/maskable/Apple·동일origin 정적 제공·사용자 PNG다운로드 제거/웹 공유 → [검증221](../verification/221-installable-pwa.md). 실제 OS 설치/외부 origin·OAuth와 #83은 별도다.

#83 입력 장벽 후보 · FR10/NFR01/02/05/06/07/08·TS18/20/26/30 → [ADR0102](../adr/0102-update-interaction-barrier.md) → native modal 전 prepare ACK 금지·busy/NACK·lease/focus 수명 → [대조 기록](../verification/83-activation-recovery.md). 실제 반복/전체 검증 전 수정 완료로 판단하지 않는다.

#225 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0103](../adr/0103-recovery-source-snapshot.md) → owner source UUID/일관된 캡처·원래 시각/출처 검증·공통 원자 재적용 → [검증225](../verification/225-recovery-source-snapshot.md). 독립 암호화 내구/항목별 expiry·최신 cutover/release·실제 운영 출구는 #25 후속이다.

#227 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0104](../adr/0104-encrypted-recovery-checkpoint.md) → 원래 expiry별 age checkpoint·원자 current·전체 인증 후 native 검사/적용 → [검증227](../verification/227-encrypted-recovery-checkpoint.md). 최신 동기 내구/cutover/release·실제 운영 매체/스케줄/RPO·RTO는 #25 후속이다.

#229 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0105](../adr/0105-current-rights-snapshot-audit.md) → 전체 인증 후 같은 MVCC의 현재 원장 집합 비교·관측 요약/읽기 전용 → [검증229](../verification/229-current-rights-snapshot-audit.md). writer 정지/동기 내구·최종 cutover/release·실제 운영 출구는 #25 후속이다.

## #231 배포 운영 완성 작업 (2026-11-13)

#229 후속으로 원본 writer 차단/최신 비교 뒤 명시 복구 재개, 기존 보존 adapter 정리, 실제 main/인증/WS 부하와 bundle/admission 보고, 비밀 비출력 배포 점검과 timer/receipt를 구현·검증한다. [ADR0106](../adr/0106-controlled-recovery-resume.md)·[검증231](../verification/231-release-operations.md). 상위24/25/26의 실제 장비·매체·이전 이미지·RPO/RTO·성능 출구는 운영자 검수로 유지한다.

## #233 Google CMP 공식 연결 설계 (2026-11-13)

사용자가 Google 개인정보 보호 및 메시지와공개문서태그사전로드/광고요청pause공식방식을명시선택했다. [ADR0107](../adr/0107-google-cmp-bootstrap.md)·approval-record/design-approval에근거를남긴다. 기록PR병합뒤제품연결·8언어정책설정·CSP/ads.txt준비와확인된시험서버teardown경합을진행한다. 실제운영147은유지한다.

## #235 공개 웹 연결과 출시 회귀

FR11/12/13/16·TS18/19/20/21/23/24/25/26/29/30/31/35/36 → [ADR0107](../adr/0107-google-cmp-bootstrap.md)·[ADR0108](../adr/0108-full-viewport-update-interaction.md)·[ADR0109](../adr/0109-current-session-google-consent-evidence.md) → 단일 Google paused bootstrap/현재 TCF·명시 세션 선택/CAS·보호 문서 새 탐색·운영자8언어 정책/nonce CSP·시험 fixture 종료와 viewport 입력 장벽 → [검증235](../verification/235-public-launch-wiring.md). 실제 계정·정책 확정·SDK 네트워크/호스트 검수는 #42/#147/#24와 구분한다.

## #237 앱 표시명 Liar Minesweeper

사용자 2026-11-16 명시 지시로 [제품 이름](../product/14-naming.md)을 변경한다. 기존 승인된 웹/PWA/공유 문구 범위이며 설치/저장·운영 식별자와 과거 이력을 유지한다. 선행 #235/PR236 완료. FR11·TS18/19/20/26/30/36 → [검증237](../verification/237-liar-minesweeper-name.md).
