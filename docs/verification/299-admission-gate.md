# #299 AdmissionGate·기능 스위치 집행과 service-status

[설계23 진입 집행과 service-status 계약](../design/23-operator-console.md#공지점검기능-스위치-fr23)과 FR23·TS52/53의 게임 서버 쪽 두 번째 단계 기록이다. #298에서 저장한 공지·점검 창·스위치를 게임 서버가 메모리에 두고, 모든 진입점에서 점검과 꺼진 기능을 거절하며, 공개 `service-status`로 알린다. 게임 웹 안내는 #301, 콘솔 화면은 #300이다.

## 만든 것

| 위치                                                    | 역할                                                                                                                                                                                              |
| ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/protocol/src/notices.rs`                        | 공개 `ServiceStatusResponse`·`ServiceNotice`·`MaintenancePlan`·`ServiceFeatures`, TS 내보내기                                                                                                     |
| `crates/protocol/src/lobby.rs`, `rooms.rs`              | 로비·다인 방 거절 코드 `maintenance`·`feature_disabled`                                                                                                                                           |
| `crates/server/src/admission/mod.rs`                    | `GateState`(Open·Scheduled·Paused), `Entry`별 거절 표(`AdmissionGate::admit`), 시각에서 읽는 `ServiceSnapshot`, 메모리 `ServiceControl`(시작 때 읽기, 명령 뒤 다시 읽기, 실패하면 1초마다 재시도) |
| `crates/server/src/admission/postgres.rs`               | 한 REPEATABLE READ transaction으로 공지·문구·창·스위치를 읽는다. 스위치 행이 7개가 아니면 읽기 실패                                                                                               |
| `crates/server/src/admission/http.rs`                   | `GET /api/v1/service-status?locale=`, `public, max-age=15`, 잘못된 query는 400, DB 없는 구성은 503                                                                                                |
| `crates/server/src/lobby/*`, `rooms/mod.rs`             | 로비 lock 안에서 gate를 읽어 Paused 첫 순간 대기열·시작 전 코드 방·대기 다인 방을 비운다. 빠른 대전·코드 방·다인 방 진입 거절, 다인 방 꺼짐이면 빈 목록, `bot_backfill` 꺼짐이면 봇 대신 대기     |
| `crates/server/src/daily/*`                             | 공식 시작은 점검 중 `daily_maintenance`, `daily_official` 꺼짐이면 시작·제출 `daily_feature_disabled`. 제재 게이트와 점검 gate를 `DailyGates` 하나로 받는다                                       |
| `crates/server/src/operations/*`                        | 새로 적용된 P4 명령은 응답 전에 메모리를 다시 읽는다(`ServiceRefresh`). live `admission`에 `scheduled`·`paused`                                                                                   |
| `crates/server/src/main.rs`, `examples/auth_fixture.rs` | 같은 `ServiceControl` 하나를 로비·데일리·live·명령·service-status에 넘긴다. 읽지 못하면 서버가 시작하지 않는다                                                                                    |
| `apps/admin-web`                                        | 대시보드 입장 타일에 점검 예정·점검 중                                                                                                                                                            |
| `deploy/render-nginx.mjs`, `deploy/tests/smoke.py`      | 공개 nginx가 service-status 200만 `public, max-age=15`로 두고 나머지 `/api/`는 `no-store`. smoke가 실제 서버·nginx로 빈 상태와 400 no-store를 확인                                                |

## 시나리오와 시험

| 시험                                                             | 확인 내용                                                                                                                                                                                                                                                                              |
| ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/protocol/tests/service_status.rs`                        | service-status JSON 모양과 모르는 필드 거절, 두 거절 코드, TS 내보내기                                                                                                                                                                                                                 |
| `crates/server/tests/admission.rs`                               | 창 시각별 Open·Scheduled·Paused, 진입 7종 × 점검·스위치 7개 표(점검이 먼저, 결과 제출은 점검 중 계속), 공지 시작 순·언어 대체·시작 전/끝난 공지 제외·가장 먼저 시작할 창, 시작 시 읽기 실패면 오류, 다시 읽기 실패 시 마지막 상태 유지와 1초 재시도·성공 뒤 멈춤                       |
| `crates/server/tests/lobby_service.rs`                           | 창 시작 시각에 lobby tick이 대기열·코드 방·다인 대기 방을 비우고 진행 매치는 그대로, 새 진입은 `maintenance`, 끝 시각에 저절로 열림, live `scheduled`·`paused`·`draining`(drain 우선). 스위치별 거절과 다인 방 빈 목록, `bot_backfill` 꺼짐에서 10초 뒤에도 대기하고 다시 켜면 봇 매치 |
| `crates/server/tests/lobby_http.rs`                              | 로비 네 명령과 방 네 의도가 503 `maintenance`, 상태 조회는 200, 스위치별 503 `feature_disabled`, 다시 켜면 다음 요청이 대기열로                                                                                                                                                        |
| `crates/server/tests/daily_http.rs`                              | `daily_official` 꺼짐이면 시작·제출·시간 제출 503이고 아무것도 저장하지 않음, 점검 중 시작 503·제출 200(저장), 열리면 시작 200                                                                                                                                                         |
| `crates/server/tests/service_status_http.rs`                     | 요청 언어·en 대체·캐시 헤더·쿠키 없음, 잘못된 언어·중복·다른 query 400 no-store, POST 405, DB 없는 구성 503                                                                                                                                                                            |
| `crates/server/tests/ops_commands.rs`                            | 새로 적용된 운영 명령만 메모리를 다시 읽고 재시도 키·충돌·변경 없음·제재 명령은 읽지 않음                                                                                                                                                                                              |
| `crates/server/tests/postgres/ops_commands.rs` (실DB·`liar_app`) | 실제 명령 서비스로 공지 게시 → 메모리 공지(ko 정규화), 지금 시작하는 점검 → 응답 시점에 Paused, 스위치 끄기, 새 `ServiceControl`이 같은 상태를 읽음(재시작 복원), 즉시 종료 → Open, 철회 → 공지 없음                                                                                   |
| `apps/admin-web/test/reads.test.tsx`                             | 입장 타일에 점검 예정·점검 중                                                                                                                                                                                                                                                          |

## Red 확인

- 프로토콜·gate·service-status·로비·데일리·명령·실DB 시험을 구현 전에 써서 모듈·변형·필드 없음으로 컴파일 실패를 확인했다.
- 운영자 웹 시험은 구현과 같은 변경에서 썼다.

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                                      | 결과                                                                                                                                                                                         |
| --------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, wasm 빌드, 타입 생성 `--check` | 통과                                                                                                                                                                                         |
| `cargo test --workspace`                                                                                  | 634 통과                                                                                                                                                                                     |
| 새 시험                                                                                                   | 프로토콜 3, gate 4, service-status 3, 명령 13(새 1), 로비 서비스 39(새 2), 로비 HTTP 14(새 1), 데일리 HTTP 19(새 1) 통과                                                                     |
| 실DB `postgres` 시험 전체                                                                                 | 249 통과(새 1)                                                                                                                                                                               |
| 운영자 서버 시험                                                                                          | 72 통과                                                                                                                                                                                      |
| 커버리지                                                                                                  | 코어 96.95%, Lobby 98.36%, Rooms 96.82%, Daily 97.70%, Operations 98.62%, `admission/mod.rs` 95.05%, 서버 전체 93.30%, 운영자 규칙 97.29%                                                    |
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build`·`build:admin`·분리 검사                        | 통과                                                                                                                                                                                         |
| 웹 단위 시험 / 운영자 웹 단위 시험                                                                        | 511 / 98 통과                                                                                                                                                                                |
| 게임 브라우저 시험 전체(새 DB)                                                                            | 151 통과, 1 실패, 21 미실행. 실패는 `auth` 공식 데일리 1440px에서 시작 확인 대화상자가 5초 안에 보이지 않은 것(서버 요청 전 화면 단계)이고, 직렬 `auth` 프로젝트라 뒤 21개가 실행되지 않았다 |
| 같은 시험만 새 DB에서 다시                                                                                | 2 통과(1440px·390px)                                                                                                                                                                         |
| `auth` 프로젝트 전체를 새 DB에서 다시                                                                     | 71 통과                                                                                                                                                                                      |
| 운영자 브라우저 시험 `test:e2e:admin`                                                                     | 11 통과                                                                                                                                                                                      |
| 배포 단위 시험, `smoke.py --browser`(service-status 15초 캐시·400 no-store 포함), `admin_smoke.py`        | 47 통과, PASS, PASS                                                                                                                                                                          |
| 문서 검사, Mermaid 검사                                                                                   | 322 문서 통과, 74 parsed 0 failures                                                                                                                                                          |

첫 전체 실행의 실패는 다시 나지 않았다. 바뀐 코드는 그 화면 단계에 닿지 않지만, 원인을 확정하지는 못했다.

## 남은 일

- 게임 웹의 공지 배너·점검·기능 꺼짐 안내 8언어와 광고 fail-closed는 #301. 그 전까지 웹은 새 거절 코드를 일반 오류로 보인다.
- 콘솔에서 공지·점검·스위치를 보내는 화면은 #300.
- 운영에서 켜려면 #300 병합 뒤 `LIAR_OPS_COMMANDS=operations`를 쓴다.
