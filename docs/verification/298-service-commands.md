# #298 공지·점검·스위치 명령과 저장

[설계23 명령과 저장 계약](../design/23-operator-console.md#공지점검기능-스위치-fr23)과 FR23·TS52/53의 게임 서버 쪽 첫 단계 기록이다. 게임 서버가 서명된 운영 명령으로 공지 게시·철회, 점검 예약·취소·즉시 종료, 기능 스위치 변경을 한 번만 적용하고 receipt를 남긴다. 메모리 반영과 진입 집행·service-status는 #299, 콘솔 화면은 #300이다.

## 만든 것

| 위치                                                  | 역할                                                                                                                                                                                                                 |
| ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/src/service.rs`                  | `NoticeKind`·`ServiceReason`(5)·`SwitchKey`(7)·`NoticeText`, 8언어 문구 검사 `notice_texts`(en 필수·겹침 없음·trim·NFC·제목 40/160B·본문 280/1120B·줄바꿈 4개·숨은 문자 거절), 시간 모양 검사                        |
| `crates/ops-protocol/src/commands.rs`                 | 명령 여섯 개, `family()`(제재·운영), `target()`, `checked()`(ID·문구·시간 모양), 결과 `conflict`. `OpsCommand`는 문구를 담아 더 이상 `Copy`가 아니다                                                                 |
| `migrations/202612240001_service_operations.sql`      | `service_notices`·`service_notice_texts`·`maintenance_windows`·`service_switches`(7행 켜짐·revision 0), receipt 결과에 `conflict`                                                                                    |
| `deploy/serving-grants.sql`                           | `liar_app`: 공지·창 SELECT·INSERT·DELETE와 철회·종료 열 UPDATE, 문구 SELECT·INSERT·DELETE, 스위치 SELECT와 값 열 UPDATE                                                                                              |
| `crates/server/src/operations/commands.rs`            | 판정 함수(`publish_result`·`schedule_result`·`notice_withdraw_result`·`maintenance_close_result`·`switch_result`), `CommandAccess`(`disabled`·`operations`·`enabled`), 서비스가 `checked()`한 명령만 저장소로 보낸다 |
| `crates/server/src/operations/command_store.rs`       | 공지·점검 변경을 transaction 잠금으로 줄 세우고 DB 시각으로 비교, 점검 예약은 같은 ID의 점검 공지를 함께 만든다. 취소는 공지 철회, 즉시 종료는 창과 공지의 끝을 지금으로                                             |
| `crates/server/src/operations/listener.rs`, `main.rs` | `LIAR_OPS_COMMANDS=operations` 해석, 켜지지 않은 계열은 404, 명령 본문 16KiB                                                                                                                                         |
| `crates/server/src/operations/command_retention.rs`   | 끝나거나 철회된 지 1년 지난 공지 삭제(문구·창 cascade)                                                                                                                                                               |
| `crates/admin-server`                                 | 콘솔이 아직 보내지 않는 P4 명령은 감사 모양이 없어 아무것도 쓰기 전에 거절(#300에서 연다). 콘솔 결과 문구에 `conflict`                                                                                               |
| `deploy/.env.example`, `container-deployment.md`      | `operations` 값 설명                                                                                                                                                                                                 |

## 시나리오와 시험

| 시험                                                             | 확인 내용                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/tests/service_commands.rs`                  | 여섯 명령의 JSON 모양·모르는 필드 거절·역할(공지 moderator, 나머지 owner)·계열, 사유·스위치 코드, 문구 경계 14가지와 언어 규칙 5가지, `checked()`의 점검 5분~24시간·공지 30일·nil ID·음수 revision                                                                                                                                                                                                                                                                                                                         |
| `crates/server/tests/ops_commands.rs`                            | 판정 함수 표, 서비스가 잘못된 문구·짧은 점검·moderator의 점검·스위치를 저장 전에 거절하고 정규화한 문구만 넘기며 아무도 대기에서 빼지 않음. `operations` 접근에서 제재는 404, 8언어 최대 공지(8KiB 초과)는 통과, 16KiB 초과는 413. 설정 값 세 가지와 잘못된 값                                                                                                                                                                                                                                                             |
| `crates/server/tests/postgres/ops_commands.rs` (실DB·`liar_app`) | ① 공지 게시·같은 키 재시도·문구 정규화 저장·예약 공지도 한도에 포함·4번째와 쓰인 ID는 `conflict`·철회·재철회 `unchanged`·없는 공지 `not_found`·DB 시각 비교(60초 과거·30일 뒤·이미 끝남) ② 점검 예약이 점검 공지를 만들고, 겹침·시작 전 즉시 종료·시작 후 취소는 `conflict`, 취소하면 공지 철회와 시간 반환, 즉시 종료는 창과 공지 끝을 지금으로 ③ 스위치 7개 기본값, revision CAS(같은 값 `unchanged`, 낡은 revision `conflict`) ④ 1년 지난 공지·창 삭제, 서비스 역할이 종류·작성자·문구·스위치 키를 바꾸거나 지우지 못함 |
| `crates/admin-server/src/domain/tests.rs`                        | P4 명령은 감사 모양이 없어 콘솔 명령 서비스가 거절한다                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |

## Red 확인

- ops-protocol 시험은 구현 전에 써서 모듈·변형 없음으로 컴파일 실패를 확인했다.
- 서버 단위·실DB 시험도 구현 전에 써서 컴파일 실패를 확인했다.
- 실DB 시험은 처음에 저장소에 정규화 전 문구를 직접 넣어 실패했다. 정규화는 명령 서비스의 일이고(단위 시험) 저장소는 받은 값을 그대로 쓰므로, 시험 도우미가 서비스처럼 `checked()`를 거치게 고쳤다.
- 운영자 도메인의 P4 거절 시험은 구현과 같은 변경에서 썼다.

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                                      | 결과                                                                                              |
| --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, wasm 빌드, 타입 생성 `--check` | 통과                                                                                              |
| `cargo test --workspace`                                                                                  | 619 통과                                                                                          |
| ops-protocol 시험                                                                                         | lib 8, commands 4, service_commands 3 통과                                                        |
| 서버 명령 단위 시험 `ops_commands`                                                                        | 12 통과                                                                                           |
| 실DB `postgres` 시험(명령 9개 포함 전체)                                                                  | 248 통과                                                                                          |
| 운영자 서버 시험                                                                                          | 72 통과                                                                                           |
| 커버리지                                                                                                  | 코어 96.95%, Operations 도메인 98.55%, 서버 전체 93.27%, 운영자 규칙 97.29%, 운영자 서비스 97.52% |
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build`·`build:admin`·분리 검사                        | 통과                                                                                              |
| 웹 단위 시험 / 운영자 웹 단위 시험                                                                        | 511 / 97 통과                                                                                     |
| 운영자 브라우저 시험 `test:e2e:admin`                                                                     | 11 통과                                                                                           |
| 배포 단위 시험, `smoke.py --browser`, `admin_smoke.py`                                                    | 47 통과, PASS, PASS                                                                               |
| 문서 검사, Mermaid 검사                                                                                   | 320 문서 통과, 74 parsed 0 failures                                                               |

## 남은 일

- 게임 서버 메모리 반영, 진입 집행(`maintenance`·`feature_disabled`), `service-status`는 #299.
- 콘솔 화면·감사 동작은 #300. 그 전까지 콘솔은 P4 명령을 거절한다.
- 운영에서 켜려면 #299·#300 병합 뒤 `LIAR_OPS_COMMANDS=operations`를 쓴다.
