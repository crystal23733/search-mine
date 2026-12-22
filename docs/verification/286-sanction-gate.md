# #286 SanctionGate와 공개 순위 제외

[설계23 진입 거절 계약](../design/23-operator-console.md#제재와-기록-관리-fr21)과 TS49 ①②⑤·TS50 ①②③의 게임 서버 쪽 구현 기록이다. #285가 만든 제재·무효화 기록을 게임 진입점과 공개 데일리 순위에 반영한다. 이용자 화면의 8언어 안내는 #288이다.

## 만든 것

| 위치                                                    | 역할                                                                                                                                      |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/protocol/src/sanctions.rs`                      | 공개 `AccountRestriction`(종류·종료 시각·사유 코드)과 데일리 403 본문. 운영자 신원·메모는 없다                                            |
| `crates/protocol/src/lobby.rs`, `rooms.rs`              | 로비 `account_restricted` 코드와 403 본문, 방 응답의 `restricted` 페이로드                                                                |
| `crates/server/src/sanctions.rs`                        | `SanctionGate` 포트와 PostgreSQL 구현. 활성 정지 중 가장 늦게 끝나는 것(영구 우선)을 부분 인덱스로 한 번 읽는다. 1초 상한, 캐시 없음      |
| `crates/server/src/lobby/http.rs`, `rooms_http.rs`      | 세션·권위 확인 뒤 `queue_join`·`room_create`·`room_join`·`ready(true)`와 방 `create`·`join`·`ready(true)`·`start`만 검사. 읽지 못하면 503 |
| `crates/server/src/daily/http.rs`                       | 공식 `start`·`submit`·`submit-timed`만 검사. 정의·내 기록·heartbeat는 그대로                                                              |
| `crates/server/src/daily/postgres_rankings.rs`          | 공개 순위에서 복원되지 않은 무효화 기록과, 순위를 읽는 시각에 활성인 순위 제외 계정의 기록을 뺀다                                         |
| `crates/server/src/main.rs`, `examples/auth_fixture.rs` | `lobby_router`·`daily_router`가 게이트를 필수 인자로 받는다. 서버와 시험용 fixture 모두 PostgreSQL 게이트를 쓴다                          |
| `packages/protocol`                                     | 위 형식의 생성 TS 타입                                                                                                                    |

## 시나리오와 시험

| 시험                                             | 확인 내용                                                                                                                                                                                                         |
| ------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/protocol/tests/sanctions.rs`             | 로비·방·데일리 거절 본문의 JSON 모양, 사유 코드 목록, TS 내보내기                                                                                                                                                 |
| `crates/server/tests/lobby_http.rs`              | 정지된 계정은 로비 네 명령과 방 네 의도에서 403과 같은 제한 내용을 받는다. 상태·준비 해제·취소·나가기는 게이트를 묻지 않고 통과한다. 해제 뒤 다음 요청은 대기열에 들어간다. 게이트를 읽지 못하면 로비·방 모두 503 |
| `crates/server/tests/daily_http.rs`              | 공식 시작·제출·시간 제출은 403이고 아무것도 저장하지 않는다. 정의·내 기록은 200. 해제 뒤 시작 200, 읽지 못하면 503                                                                                                |
| `crates/server/tests/postgres/sanction_gate.rs`  | 순위 제외·닉네임 초기화·끝난 정지는 묻지 않는다. 여러 정지 중 가장 늦게 끝나는 것, 영구 우선, 해제 즉시 반영, 다른 계정 무관                                                                                      |
| `crates/server/tests/postgres/daily_rankings.rs` | 무효화 기록과 순위 제외 계정이 공개 순위에서 빠지고 원본 기록 수는 그대로. 복원·기간 종료·해제된 영구 제외는 다시 보인다                                                                                          |

## Red 확인

- 프로토콜·로비/방·데일리 시험은 먼저 쓰고 컴파일 실패를 확인했다.
- 순위 시험은 SQL을 고치기 전에 세 기록이 모두 보이는 기대값 실패를 확인했다.
- 게이트 구현을 먼저 쓴 실DB 시험은 해제 조건을 빼면 실패하는 것을 확인하고 되돌렸다.

## 실행한 검사 (로컬, 2026-12-23)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                        | 결과                                                                                        |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| `yarn format:check`, `lint`, `typecheck`, `types:check`                                     | 통과                                                                                        |
| `yarn test`                                                                                 | 웹 493, 운영자 83 통과                                                                      |
| `yarn build`, `build:admin`, 운영자 분리 검사                                               | 통과                                                                                        |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과                                                                                        |
| `cargo test --locked --workspace`                                                           | 604 통과                                                                                    |
| wasm 검사, 두 TS 타입 내보내기 `--check`                                                    | 통과                                                                                        |
| `cargo test -p liar-server --test postgres -- --ignored`                                    | 244 통과                                                                                    |
| `cargo test -p liar-admin-server -- --include-ignored`                                      | 61 통과                                                                                     |
| 코어 커버리지                                                                               | 96.95%                                                                                      |
| 게임 서버 커버리지 (`check_auth_coverage.py`)                                               | 677 통과. 영역 모두 95% 이상, 전체 93.17%. `sanctions.rs` 96.15%, 데일리 HTTP·순위 SQL 100% |
| 운영자 커버리지                                                                             | 75 통과. 98.28% / 97.94%                                                                    |
| `deploy/tests/smoke.py --browser` (최신 develop 위로 rebase한 트리)                         | PASS. 실제 서버가 PostgreSQL 게이트로 로그인·대전·데일리 흐름을 그대로 통과                 |
| `python3 scripts/validate_docs.py`, Mermaid 검사, `git diff --check`                        | 통과                                                                                        |

## 남은 일

- 웹은 아직 새 거절 코드를 모르는 오류로 보고 일반 오류 문구를 보여 준다. 8언어 안내·종료 시각 표시·정책 문서는 #288이다. 명령 경로는 그때까지 운영에서 꺼져 있어 실제 제재 행이 생기지 않는다.
- 신고 제출의 거절은 신고 기능(P5)을 만들 때 같은 게이트로 더한다.
