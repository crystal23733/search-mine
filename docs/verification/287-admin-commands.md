# #287 운영자 콘솔 제재·기록 명령

[설계23 콘솔 명령 계약](../design/23-operator-console.md#제재와-기록-관리-fr21)과 TS49(서명·멱등·역할·재입력)·TS50(무효화·복원)의 운영자 쪽 구현 기록이다. #285가 만든 게임 서버 명령 경로를 운영자 서버와 콘솔 화면에서 쓴다. 이용자에게 보이는 8언어 안내와 정책 문서, 운영에서 명령 경로를 켜는 일은 #288이다.

## 만든 것

| 위치                                                           | 역할                                                                                                                                                                                                 |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol`                                          | 권한 `issue_sanctions`(moderator)·`issue_permanent_sanctions`(owner, 재인증). 기간 목록과 이름                                                                                                       |
| `crates/admin-protocol`                                        | `CommandSubmission`·`CommandOutcome`, 화면용 `ConsoleCommand`(ops 명령과 같은 JSON), 제재 이력 `SanctionView`, 데일리 기록 `invalidated`, 감사 동작 여섯 개, 오류 `confirmation_mismatch`            |
| `crates/admin-server/src/domain`                               | 메모 검사(200 grapheme·숨은 문자), 재입력 비교, 명령별 권한·대상·감사 모양, 감사 `requested`→결과 행                                                                                                 |
| `crates/admin-server/src/application/commands.rs`              | `CommandService`: 본문 검사→복구 격리→대상 확인→영구면 owner·재인증→재입력→`requested`→전송→결과 감사. 시작 때 결과 없는 `requested`를 receipt로 보정                                                |
| `crates/admin-server/src/infra`                                | 서명 HTTP 클라이언트 공용화(`OpsClient`), 게임 서버 명령·receipt 어댑터, 제재 이력·무효화 조회 SQL, 감사 `command_key` 열과 미확정 조회                                                              |
| `migrations/202612230001_operator_sanction_reads.sql`          | `ops_read.account_sanctions` view(끝난 지 1년 안, 격리 중 비어 있음), `daily_records.invalidated`, 이력·감사 인덱스                                                                                  |
| `crates/admin-server/src/main.rs`, `examples/admin_fixture.rs` | 명령 어댑터 조립(설정 없으면 꺼짐)과 시작 보정 작업. 시험용 대역 게임 서버                                                                                                                           |
| `apps/admin-web`                                               | `POST /api/commands`, 제재 대화상자(종류·기간·적용 효과·사유·메모·재입력), 해제·데일리 무효화/복원 대화상자, 이용자 상세 배지·이력·데일리 칸, 데일리 상태 열, 감사 로그의 기간·결과·메모, ko/en 문구 |

## 시나리오와 시험

| 시험                                                          | 확인 내용                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol` 단위                                    | 역할별 권한 표, 재인증이 필요한 권한 세 개                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `crates/admin-protocol/tests/commands.rs`                     | 여섯 명령이 ops 형식과 같은 JSON, 바깥·명령 안의 모르는 필드 거절, TS 내보내기                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `crates/admin-server/src/domain/tests.rs`                     | 메모 경계(200자·숨은 문자·빈 값), 닉네임·ID 끝 6자리 재입력, 명령별 권한과 대상, 감사 모양                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `crates/admin-server/tests/commands.rs` (실DB·서명 검증 대역) | ① moderator 명령이 서명돼 도착하고 감사 `requested`·`succeeded`가 남으며 메모는 게임 서버로 가지 않는다 ② 영구 조치는 owner·새 패스키·재입력이 모두 맞아야 가고, 틀린 재입력은 키 없는 거절 감사만 남는다. 영구 해제도 재인증 ③ 게임 서버 403·409·꺼짐·응답 없음·잘못된 본문이 각각의 콘솔 응답과 결과 감사가 되고, 응답이 사라진 명령은 1분 뒤 시작 보정으로 `succeeded` 또는 `not_received`가 된다 ④ 복구 격리 중이거나 `requested`를 쓰지 못하면 아무것도 보내지 않는다 ⑤ 이용자 상세가 1년 이력·상태·발행/해제 운영자와 무효화 수를, 데일리 기록이 무효화 여부를 보인다 |
| `crates/admin-server/tests/lookup.rs`                         | 조회 역할이 읽는 열 목록에 새 사유 코드 열 두 개를 검토해 더했다. 상세·기록 응답 필드 목록 갱신                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `apps/admin-web/test/sanctions.test.tsx`                      | 재입력·메모 길이 규칙, 같은 명령은 같은 키·바뀌면 새 키, 권한별 버튼, 7일 정지(재인증 없음·메모 200자), 응답 없음 뒤 같은 키 재전송, 닉네임 초기화, owner 영구 정지(재인증·재입력), 닉네임 없는 계정, 해제(영구는 owner), 결과 문구와 다시 읽기, 데일리 무효화·복원, viewer는 버튼 없음                                                                                                                                                                                                                                                                                     |
| `apps/admin-web/test/http-api.test.ts`                        | 명령은 한 번만 보낸다(요청 상한·응답 없음에도 다시 보내지 않음), 새 오류 코드                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `tests/e2e/admin/console.spec.ts`                             | 실제 운영자 서버·PostgreSQL·대역 게임 서버에서 7일 정지(메모)→owner 영구 정지(만료된 패스키 거절→재인증→재입력)→두 제재 해제→데일리 무효화·복원→감사 로그 확인                                                                                                                                                                                                                                                                                                                                                                                                              |

## Red 확인

- 도메인·통합 시험과 웹 시험은 구현 전에 쓰고 컴파일 실패·모듈 없음으로 실패를 확인했다.
- 프로토콜 JSON 시험은 타입과 같은 변경에서 썼고, 따로 실패를 실행해 확인하지는 않았다.
- 기존 조회 시험 세 개(열 목록·상세 필드·기록 필드)는 새 열과 필드로 실패한 것을 보고 검토한 뒤 기대값을 고쳤다.
- 코드 리뷰에서 재입력 거절 감사 행에 `command_key`가 붙으면, 같은 키로 다시 보낸 명령의 응답이 사라졌을 때 시작 보정이 그 거절을 결과로 읽어 건너뛴다는 점을 찾았다. 거절 행에 키가 없어야 한다는 기대값으로 실패를 먼저 확인한 뒤 고쳤다.

## 실행한 검사 (로컬, 2026-12-23)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                        | 결과                                                                    |
| ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `yarn format:check`, `lint`, `typecheck`, `types:check`                                     | 통과                                                                    |
| `yarn test`                                                                                 | 웹 493, 운영자 97 통과                                                  |
| `yarn build`, `build:admin`, 운영자 분리 검사                                               | 통과                                                                    |
| `yarn test:e2e:admin` (실제 운영자 서버·PostgreSQL·대역 게임 서버, Chromium 1440px 한국어)  | 11 통과                                                                 |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과. ts-rs 경고 6개는 기존 `liar-protocol`의 것 그대로                 |
| `cargo test --locked --workspace`                                                           | 612 통과                                                                |
| wasm 검사, 두 TS 타입 내보내기 `--check`                                                    | 통과                                                                    |
| `cargo test -p liar-admin-server -- --include-ignored`                                      | 71 통과                                                                 |
| `cargo test -p liar-server --test postgres -- --ignored`                                    | 244 통과                                                                |
| 코어 커버리지                                                                               | 96.95%                                                                  |
| 게임 서버 커버리지 (`check_auth_coverage.py`)                                               | 677 통과. 영역 모두 95% 이상, 전체 93.17%                               |
| 운영자 커버리지 (`check_admin_coverage.py`)                                                 | 88 통과. 규칙 98.36%, 서비스 97.82%                                     |
| 운영자 웹 커버리지                                                                          | 줄 95.87% (기준 80%)                                                    |
| `deploy/tests` 단위 시험, `admin_smoke.py`, `smoke.py --browser`                            | 47 통과, 운영자 배포 PASS(새 view 권한 포함 `db-setup`), 게임 배포 PASS |
| `python3 scripts/validate_docs.py`, Mermaid 검사, `git diff --check`                        | 통과                                                                    |

## 남은 일

- 명령 경로는 운영에서 꺼져 있다(`LIAR_OPS_COMMANDS`). #288에서 이용자 8언어 안내·정책 문구 초안·켜는 절차를 만들었고, 정책 게시 뒤 운영자가 환경파일에서 켠다. 콘솔의 이용자 안내 미리보기는 두지 않기로 했다([설계23](../design/23-operator-console.md#제재와-기록-관리-fr21)).
- 운영 서버를 올린 뒤 `db-setup`을 다시 실행해야 새 view 권한이 생긴다.
- 영구 제재의 재입력은 화면이 버튼을 켜는 기준일 뿐이고, 결정은 운영자 서버가 다시 비교해서 한다.
