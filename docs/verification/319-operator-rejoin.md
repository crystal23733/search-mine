# #319 비활성 운영자가 새 초대로 같은 계정에 돌아오기

비활성화한 운영자를 되돌릴 방법이 없던 문제를 고친 기록이다. 예전에는 같은 Google 계정으로 새 초대를 쓰면 `already_registered`로 거절되어, 실수로 비활성화했거나 패스키를 모두 잃은 운영자는 다시 돌아올 수 없었다. 요구 ID는 FR19, 시나리오는 TS47, 계약은 [설계23 "비활성 운영자의 복귀"](../design/23-operator-console.md)다.

## 정한 것

- "다시 켜기" 버튼 대신 owner의 새 초대 코드로 돌아온다. 버튼으로 되살리면 비활성화의 이유였을 수 있는 예전 패스키(잃어버린 기기)가 다시 통하기 때문이다.
- 같은 운영자 ID가 초대 역할의 `active`가 된다. 표시 이름은 새로 입력한 값이고, 예전 패스키는 모두 지우고 새 패스키 하나만 남긴다. 감사는 `operator.reactivated`다.
- 새 패스키는 예전과 같은 운영자 ID를 사용자 식별자(user handle)로 쓴다.
- 초대 없는 로그인은 비활성 운영자도 모르는 사람과 같이 거절한다. 활성 운영자의 계정으로 쓴 초대는 지금처럼 `already_registered`다.
- Google 단계와 패스키 등록 사이에 다른 등록이 먼저 운영자를 되살렸으면, 늦은 쪽은 `invitation_invalid`로 거절되고 아무것도 바뀌지 않는다(그 초대도 소비되지 않는다).

## 코드

| 위치                                                | 내용                                                                                                                                                                  |
| --------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `migrations/202612240007_operator_rejoin.sql`       | 인증 거래의 등록 단계가 돌아오는 운영자를 가리킬 수 있게 제약을 바꾼다. 로그인 확인 단계만 운영자가 꼭 있어야 하고, Google 단계는 없어야 한다. 다시 적용해도 안전하다 |
| `deploy/admin/admin-grants.sql`                     | `liar_admin_auth`에 `operators(display_name)` UPDATE                                                                                                                  |
| `crates/admin-server/src/infra/postgres/sign_in.rs` | 초대+비활성 운영자는 등록 단계로 보낸다. 등록 때 아직 비활성인지 다시 확인하고 복귀·패스키 교체·digest 키 갱신·감사를 한 transaction에서 한다                         |
| `crates/admin-server/src/application/access.rs`     | 돌아오는 운영자의 패스키 user handle은 원래 운영자 ID                                                                                                                 |
| `crates/admin-protocol`, `packages/admin-protocol`  | 감사 동작 `operator.reactivated`                                                                                                                                      |
| `apps/admin-web` 운영자 관리·문구(ko/en)            | 비활성 행에 돌아오는 방법 안내, 비활성화 경고 문구 수정, 감사 동작 이름                                                                                               |
| `docs/workflow/operator-console.md`                 | 되돌리기와 패스키를 잃었을 때의 절차                                                                                                                                  |

## Red 확인

- 실DB 복귀 시험은 구현 전에 Google 단계에서 `result=denied`로 실패했다.
- 패스키 user handle 검사는 `access.rs` 수정을 빼면 실패한다.
- 운영자 화면 시험 2개는 문구와 안내가 없어 실패했다.

## 운영 반영

이 버전을 올린 뒤에는 게임 스택의 migration과 `admin run --rm db-setup`을 실행해야 한다(새 권한).

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                             | 결과                                |
| ---------------------------------------------------------------- | ----------------------------------- |
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build:admin` | 통과                                |
| 운영자 웹 단위                                                   | 126 통과                            |
| 운영자 화면과 게임 웹 분리 검사                                  | 통과                                |
| `cargo fmt`·`clippy -D warnings`                                 | 통과(복잡한 형식에 이름을 붙인 뒤)  |
| Rust workspace                                                   | 677 통과                            |
| 운영자 서버(실DB 포함) 커버리지 실행                             | 106 통과. 규칙 98.47%·서비스 97.97% |
| 게임 서버 실DB(`--ignored`, migration 연쇄를 여러 schema에 적용) | 259 통과                            |
| 새 DB에 migration 두 번 적용                                     | 통과                                |
| 배포 단위                                                        | 47 통과                             |
| 운영자 브라우저 시험                                             | 13 통과                             |
| `validate_docs.py` / Mermaid / `git diff --check`                | 331 / 74 통과·0 실패 / 통과         |

게임 웹 코드는 바꾸지 않아 게임 브라우저 시험은 돌리지 않았다.
