# #285 제재·기록 무효화 명령과 receipt

[설계23 명령 경로 계약](../design/23-operator-console.md#운영-명령과-내부-ops-api)과 TS49 ①④⑤·TS50 ①②의 게임 서버 쪽 구현 기록이다. 운영자 서비스가 서명해 보내는 명령 여섯 개를 게임 서버가 받아 한 transaction에서 대상과 receipt를 함께 쓴다. 진입 거절·순위 제외(#286)와 콘솔 화면(#287), 이용자 안내(#288)는 뒤 이슈다.

## 만든 것

| 위치                                                                   | 역할                                                                                                                                                                                                   |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `crates/ops-protocol/src/commands.rs`                                  | `CommandRequest`(키·운영자·역할·명령), 명령 여섯 개, 기간·조치 사유·되돌림 사유 코드, `CommandReceipt`·`CommandResult`. 자유 텍스트와 모르는 필드는 읽지 않는다. 영구 조치는 owner, 나머지는 moderator |
| `migrations/202612220003_operator_commands.sql`                        | `account_sanctions`, `daily_completion_invalidations`, `ops_command_receipts`. 종류·사유·결과 코드와 해제·복원 열의 짝, 닉네임 초기화의 즉시 종료를 표가 직접 거절한다                                 |
| `deploy/serving-grants.sql`                                            | `liar_app`은 제재 행을 쓰고 지우고 해제 열만 고친다. receipt는 쓰고 지우기만 한다                                                                                                                      |
| `crates/server/src/operations/commands.rs`                             | 역할·빈 ID 검사, 대상 상태별 결과 규칙, 요청 digest(운영자 ID+명령), 처음 적용된 정지·닉네임 초기화 뒤 대기 중인 놀이에서 빼기                                                                         |
| `crates/server/src/operations/command_store.rs`                        | receipt 조회→대상 잠금→효과→receipt를 한 transaction으로. 같은 키가 동시에 오면 늦은 쪽은 먼저 커밋된 결과를 돌려준다. 1.5초 상한                                                                      |
| `crates/server/src/operations/command_retention.rs`                    | 정리 작업 `command_retention` 단계: receipt 7일, 끝난 제재 1년. 영구 제재는 해제 전까지 남는다                                                                                                         |
| `crates/server/src/operations/listener.rs`                             | `LIAR_OPS_COMMANDS=enabled`일 때만 `POST /ops/v1/commands`와 `GET /ops/v1/commands/{command_key}`. 서명·크기·동시 처리 상한은 조회와 같다                                                              |
| `crates/server/src/lobby/service.rs`, `lobby/rooms.rs`, `rooms/mod.rs` | 빠른 대전 대기열·1:1 코드 방·라운드 시작 전 다인 방에서 계정을 빼되, 진행·결과 단계 방과 진행 매치는 그대로 둔다. 이용자가 직접 나간 것과 같은 경로다                                                  |
| `crates/server/src/main.rs`                                            | 명령이 켜지면 연결 두 개짜리 전용 풀로 저장소를 만든다. 게임 연결을 기다리거나 붙잡지 않는다                                                                                                           |
| `deploy/compose.yml`                                                   | `LIAR_OPS_COMMANDS: disabled`. #288에서 8언어 정책 문서를 고친 뒤 켠다                                                                                                                                 |
| `scripts/check_auth_coverage.py`                                       | 게임 서버 Operations 영역의 95% 기준에 명령 규칙 파일 `operations/commands.rs`를 더했다                                                                                                                |

## 시나리오와 시험

| 시험                                           | 확인 내용                                                                                                                                                                                                                                                                                                                                                                                 |
| ---------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/tests/commands.rs`        | JSON 모양, 모르는 기간·사유·메모·명령 거절, 역할 규칙, 코드 목록, receipt 모양                                                                                                                                                                                                                                                                                                            |
| `crates/server/tests/ops_commands.rs` 규칙     | 해제는 없는 대상·닉네임 초기화·끝난 제재·영구 제재(owner만, 끝났어도)를 구분한다. 무효화·복원·초기화·제재의 결과                                                                                                                                                                                                                                                                          |
| `crates/server/tests/ops_commands.rs` 서비스   | 모자란 역할과 빈 ID는 저장소에 닿기 전에 거절. digest는 키·역할과 무관하고 운영자·명령에 따라 바뀐다. 처음 적용된 정지·초기화만 대기 중인 놀이에서 뺀다(재시도·변화 없음·없는 대상·순위 제외는 빼지 않음)                                                                                                                                                                                 |
| `crates/server/tests/ops_commands.rs` listener | 꺼져 있으면 두 경로 모두 404. 켜져 있으면 receipt, 403·409·503·400 코드, 메모가 붙은 본문 400, 다른 키 서명과 서명 뒤 본문 바꿔치기 401. receipt 조회의 대문자·빈 UUID 400, 없는 키 404                                                                                                                                                                                                   |
| `crates/server/tests/ops_commands.rs` 설정     | `enabled`/`disabled`만 받는다. listener 없이 켜면 시작하지 않는다                                                                                                                                                                                                                                                                                                                         |
| `crates/server/tests/postgres/ops_commands.rs` | 실제 migration과 `deploy/serving-grants.sql`을 적용한 새 DB에서 `liar_app`으로: 정지·영구 순위 제외·해제·재해제·영구 제재 해제 권한·만료된 제재·닉네임 초기화·없는 대상, 같은 키 재시도와 다른 내용 거절, 거절된 명령은 receipt 없음, 무효화·복원 반복과 원본 삭제 시 함께 삭제, 같은 키 세 개 동시 전송이 한 번만 적용, 제재 내용·receipt 고치기·TRUNCATE 거절과 표 규칙, 보존 기한 정리 |
| `crates/server/tests/rooms_policy.rs`          | 대기·준비 단계 방에서는 빠지고 방장이 넘어간다. 진행·결과 단계 방은 그대로                                                                                                                                                                                                                                                                                                                |
| `crates/server/tests/lobby_service.rs`         | 대기열·1:1 코드 방 손님·다인 대기 방에서 빠지고, 다시 들어갈 수 있다                                                                                                                                                                                                                                                                                                                      |
| `deploy/tests/smoke.py`                        | compose의 명령 꺼짐 기본값과, 배포된 listener가 서명된 명령에 404로 답하는 것                                                                                                                                                                                                                                                                                                             |

## Red 확인

- 프로토콜·서버·DB·방·로비 시험을 먼저 쓰고 컴파일 실패를 확인했다.
- 실DB 시험이 두 결함을 찾았다. 닉네임 초기화 행의 종료 시각 검사가 빈 종료 시각을 통과시켰고(NULL 비교), 영구 제재의 끝남 여부가 NULL이 되어 해제 명령이 거절 대신 503이 됐다. 둘 다 고친 뒤 통과했다.
- 서비스의 대기 해제 호출을 빼면 서비스 시험이 실패하는 것을 확인하고 되돌렸다.

## 실행한 검사 (로컬, 2026-12-22~23)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                                     | 결과                                                                                           |
| -------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`              | 통과. clippy는 처음 시험의 불필요한 참조 두 곳으로 실패했고 고친 뒤 통과                       |
| `cargo test --locked --workspace`                                                                        | 600 통과                                                                                       |
| `cargo check -p liar-wasm --target wasm32-unknown-unknown`, 두 TS 타입 내보내기 `--check`                | 통과                                                                                           |
| `cargo test -p liar-server --test postgres -- --ignored`                                                 | 242 통과                                                                                       |
| `cargo test -p liar-admin-server -- --include-ignored` (바뀐 `serving-grants.sql` 적용)                  | 61 통과                                                                                        |
| 코어 커버리지                                                                                            | 96.95%                                                                                         |
| 게임 서버 커버리지 (`check_auth_coverage.py`)                                                            | 673 통과. Operations 영역에 명령 규칙 파일을 더해 99.36%, 다른 영역 모두 95% 이상, 전체 93.12% |
| 운영자 커버리지 (`check_admin_coverage.py`)                                                              | 75 통과. 규칙 98.28%, 서비스 97.94%                                                            |
| `deploy/tests/smoke.py --browser`, `admin_smoke.py`, `backup_smoke.py` (최신 develop 위로 rebase한 트리) | 모두 PASS. 배포 구성의 `LIAR_OPS_COMMANDS: disabled`와 서명된 명령 요청 404 확인               |
| `python3 -m unittest discover -s deploy/tests -p "test_*.py"`                                            | 47 통과                                                                                        |
| `python3 scripts/validate_docs.py`, Mermaid 검사, `git diff --check`                                     | 314 문서, Mermaid 74/0, 통과                                                                   |

## 남은 일

- 진입 거절(`SanctionGate`)과 공개 순위 제외·무효화 반영은 #286, 콘솔 명령 화면과 운영 감사는 #287, 8언어 안내와 정책 문서는 #288이다.
- 명령 경로는 #288 전까지 운영에서 꺼져 있다. 제재 회피 대비 digest 보관, 이의 제기 절차, 보존 기간은 법률 검토가 필요하다.
