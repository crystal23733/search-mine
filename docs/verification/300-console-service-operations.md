# #300 공지·점검·스위치 명령 API와 콘솔 화면

[설계23 콘솔 명령과 화면 계약](../design/23-operator-console.md#공지점검기능-스위치-fr23)과 FR23·TS52/53의 운영자 쪽 단계 기록이다. #298에서 게임 서버가 받게 된 P4 명령 여섯 개를 운영자 서버가 권한·형식을 확인하고 감사를 남겨 보내며, 콘솔에 공지·점검·기능 스위치 화면을 더한다. 게임 웹 안내는 #301이다.

## 만든 것

| 위치                                                                                   | 역할                                                                                                                                                     |
| -------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/src/lib.rs`                                                       | 권한 `manage_notices`(moderator)·`manage_service`(owner, 재인증)                                                                                         |
| `crates/admin-protocol/src/commands.rs`, `lib.rs`                                      | `ConsoleCommand`에 공지 게시·철회, 점검 예약·취소·즉시 종료, 스위치 변경. 감사 동작 6개                                                                  |
| `crates/admin-protocol/src/reads.rs`                                                   | `ServiceView{now, live, notices, windows, switches}`와 공지·창·스위치 상태 DTO, TS 내보내기                                                              |
| `crates/admin-server/src/domain/commands.rs`, `audit.rs`                               | 명령별 권한(`entry_permission`), 감사 대상 `notice`·`maintenance_window`·`switch`, detail 사실값(문구는 복사하지 않음)                                   |
| `crates/admin-server/src/application/commands.rs`                                      | `checked()`로 게임 서버와 같은 검사·정규화 뒤 전송. 복구 격리는 제재 계열에만                                                                            |
| `crates/admin-server/src/domain/service.rs`, `application/lookup.rs`, `http/lookup.rs` | `GET /api/service`(`read_operations`): 공지·창·스위치와 live를 함께 읽고 운영자 ID를 지금 이름으로                                                       |
| `crates/admin-server/src/infra/postgres/reads.rs`                                      | 세 view를 함께 읽는다                                                                                                                                    |
| `migrations/202612240002_operator_service_reads.sql`                                   | `ops_read.service_notices`·`maintenance_windows`·`service_switches`. 상태는 DB 시각으로 계산, 끝난 지 30일 안, 문구는 en·ko·ja·zh-CN·es·pt-BR·de·fr 순서 |
| `crates/admin-server/examples/admin_fixture.rs`                                        | 브라우저 시험용 게임 서버 대역이 P4 명령을 DB에 적용하고 충돌·변경 없음을 돌려준다                                                                       |
| `apps/admin-web/src/services/notices.ts`                                               | 8언어 목록, 제목 40자·160바이트, 본문 280자·1120바이트·줄바꿈 4개, 공지 30일·점검 5분~24시간, 사람이 보는 글자 수(`Intl.Segmenter`)                      |
| `apps/admin-web/src/ui/organisms/NoticeEditor.tsx`                                     | 언어 칩(English 필수·작성됨 표시), 제목·본문과 글자 수, 텍스트로만 보이는 미리보기, 시작(지금·시각)·끝 입력                                              |
| `apps/admin-web/src/pages/Notices.tsx`                                                 | 공지 표, 새 공지(종류·시각·문구·사유), 시작 전이거나 보이는 안내·장애 공지만 철회                                                                        |
| `apps/admin-web/src/pages/Maintenance.tsx`                                             | 입장 상태·진행 매치 타일, 점검 창 표, 예약·취소·지금 종료(재인증), 10초마다 백그라운드 갱신                                                              |
| `apps/admin-web/src/pages/Switches.tsx`                                                | 7개 스위치의 끄면 생기는 일·상태·마지막 변경, 읽은 revision으로 변경, `conflict`면 다시 읽고 안내                                                        |
| `apps/admin-web/src/pages/Audit.tsx`, `locales/*.json`                                 | 감사 상세에 종류·기간·언어·켬/끔, ko/en 문구                                                                                                             |

공지·창 ID는 대화상자가 열릴 때 한 번 만들어 `command_key`와 따로 둔다. 응답을 못 받은 게시를 고쳐 다시 보내도 같은 ID라, 앞 요청이 실제로 적용됐다면 `conflict`가 되어 공지가 둘이 되지 않는다.

## 시나리오와 시험

| 시험                                                   | 확인 내용                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/src/lib.rs` 단위 시험             | 역할별 권한 표와 재인증이 필요한 권한 목록에 새 두 권한                                                                                                                                                                                                                                                                                                       |
| `crates/admin-protocol/tests/commands.rs`              | 콘솔 명령 20쌍이 운영 명령과 같은 JSON, 새 타입 TS 내보내기                                                                                                                                                                                                                                                                                                   |
| `crates/admin-server/src/domain/tests.rs`              | P4 명령별 권한, 감사 동작·대상·사유·detail 모양                                                                                                                                                                                                                                                                                                               |
| `crates/admin-server/tests/commands.rs` 실DB (TS52/53) | 격리 중에도 moderator 공지 게시가 적용되고 제목이 정규화된다. viewer 403, moderator의 스위치 403, 재인증 없는 owner 428, en 없는 공지·4분 창·재입력 값은 400. 감사 detail과 대상 `bot_backfill`                                                                                                                                                               |
| 같은 파일 실DB                                         | `GET /api/service`가 상태·순서·운영자 이름·문구 순서·스위치 7개 순서를 돌려주고, 비로그인은 401                                                                                                                                                                                                                                                               |
| `crates/admin-server/tests/lookup.rs`                  | 새 view의 사유 열이 허용된 열 이름 목록과 맞는다(seed·보드 열 없음)                                                                                                                                                                                                                                                                                           |
| `apps/admin-web/test/service.test.tsx`                 | 문구 규칙(언어 유지, en 필수, 글자·바이트 상한), 시각 변환. viewer는 버튼 없이 목록만. moderator 게시: 응답 없음 뒤 고쳐 보내면 키는 새로, 공지 ID는 그대로. 철회 버튼은 철회할 수 있는 공지에만. 점검 상태 타일·10초 갱신·owner 예약(재인증, 지금 시작)·5분 미만 막기·취소·지금 종료. 스위치 효과·마지막 변경, `conflict` 뒤 다시 읽기, revision을 담은 변경 |
| `apps/admin-web/test/reads.test.tsx`                   | 메뉴 운영 그룹 순서                                                                                                                                                                                                                                                                                                                                           |
| `tests/e2e/admin/console.spec.ts`                      | 실제 운영자 서버·fixture에서 owner가 공지 게시·철회, 점검 예약(5분 미만 경고 뒤)·취소, 봇 채우기 끄기·켜기를 하고 감사 로그에 동작 다섯 개가 남는다. moderator·viewer 메뉴에 세 화면                                                                                                                                                                          |

## Red 확인

- 권한 표·명령 쌍·도메인 권한·실DB 시험을 구현 전에 썼다. 컴파일 시도는 첫 crate에서 멈춰 `ManageNotices`·`ManageService` 없음 오류만 직접 확인했고, 뒤 crate의 실패는 따로 보지 못했다.
- 운영자 웹 `service.test.tsx`는 화면 모듈이 없어 실패하는 것을 확인한 뒤 구현했다.
- 운영자 브라우저 시험의 새 장면과 메뉴 기대값은 구현 뒤에 썼다.

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                                      | 결과                                                                                       |
| --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, wasm 빌드, 타입 생성 `--check` | 통과                                                                                       |
| `cargo test --workspace`                                                                                  | 634 통과                                                                                   |
| 운영자 서버 시험(실DB 포함 `--include-ignored`)                                                           | 74 통과(새 실DB 2)                                                                         |
| 실DB `postgres` 시험 전체(게임 서버)                                                                      | 249 통과                                                                                   |
| 커버리지                                                                                                  | 코어 96.95%, 서버 전체 93.32%, Operations 98.62%, 운영자 규칙 98.10%, 운영자 서비스 97.79% |
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build`·`build:admin`·분리 검사                        | 통과                                                                                       |
| 웹 단위 시험 / 운영자 웹 단위 시험                                                                        | 511 / 109 통과(새 11)                                                                      |
| 운영자 브라우저 시험 `test:e2e:admin`                                                                     | 12 통과(새 1)                                                                              |
| 게임 브라우저 시험 전체(새 DB)                                                                            | 173 통과                                                                                   |
| 배포 단위 시험, `smoke.py --browser`, `admin_smoke.py`                                                    | 47 통과, PASS, PASS                                                                        |
| 문서 검사, Mermaid 검사                                                                                   | 323 문서 통과, 74 parsed 0 failures                                                        |

## 남은 일

- 게임 웹의 공지 배너·점검·기능 꺼짐 안내 8언어와 광고 fail-closed는 #301.
- 운영에서 P4를 켜려면 업데이트 뒤 `admin run --rm db-setup`으로 새 view를 만들고 `LIAR_OPS_COMMANDS=operations`를 쓴다.
- 화면 낭독기 실기기 확인은 하지 않았다.
