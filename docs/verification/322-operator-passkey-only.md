# #322 운영자 콘솔 패스키 전용 로그인

운영자 로그인에서 Google 단계를 없애고 초대 코드와 패스키만 쓰도록 바꾼 기록이다. 결정은 [ADR0114](../adr/0114-operator-passkey-only-sign-in.md), 계약은 [설계23 운영자 인증](../design/23-operator-console.md#운영자-인증), 요구 ID는 FR19, 시나리오는 TS46/TS47이다. 게임 이용자의 Google·Apple·카카오·네이버 로그인은 바뀌지 않는다.

## 바뀐 동작

- 로그인: "패스키로 로그인" 한 번이다. 서버는 누가 로그인하는지 묻지 않고 허용 목록이 빈 challenge를 준다. 기기가 고른 패스키의 사용자 식별자(운영자 ID)와 credential ID로 저장된 패스키 하나를 찾아 서명을 확인한다.
- 거절: 모르는 패스키, 다른 운영자의 ID를 붙인 패스키, 비활성 운영자의 패스키, 서명 실패는 모두 403 `passkey_rejected`와 감사 `login.denied`다. 감사의 운영자 ID는 저장된 패스키의 서명이 맞은 경우(비활성 운영자)에만 남는다.
- 등록: 초대 코드를 확인하면 바로 패스키 등록 단계다(204와 흐름 쿠키). 패스키는 기기에 저장되어야 한다(`residentKey: required`).
- 복귀: owner가 비활성 행의 "복귀 초대"로 돌아올 운영자를 정한 코드를 만든다. 대상이 비활성이 아니거나 없으면 409 `conflict`다. 감사 `operator.invited`의 대상은 돌아올 운영자다. 일반 초대는 항상 새 운영자다.
- 흐름 쿠키는 `SameSite=Strict`, 5분이다. 시작(`assert/options`, 초대 확인)은 출처별 상한을 함께 쓴다.
- 없어진 것: `/api/auth/login/start`, `/api/auth/google/callback`(둘 다 404), Google OIDC 어댑터와 JWT 의존성, subject digest와 그 키, `operator_identities`, `oauth`·`verifying` 단계, Google 설정·비밀 파일, `admin_outbound` 망.

## 코드

| 위치                                                                           | 내용                                                                                                                                              |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `migrations/202612270001_operator_passkey_only.sql`                            | 진행 중 로그인 삭제, Google 단계 열·제약 삭제, 단계 제약 교체, `operator_identities` 삭제, 초대에 `returning_operator_id`. 다시 적용해도 안전하다 |
| `crates/admin-server/src/infra/webauthn.rs`, `Cargo.toml`                      | `conditional-ui` 기능으로 사용자 이름 없는 확인. 등록 옵션은 `residentKey: required`, 로그인 옵션에서 `mediation` 제거                            |
| `crates/admin-server/src/{ports,application/access,infra/postgres/sign_in}.rs` | OIDC 포트·흐름 제거, `start_flow(FlowStart)`, `passkey(operator, credential)`, 서명 확인 뒤에만 운영자를 감사에 남김                              |
| `crates/admin-server/src/infra/postgres/operators.rs`, `admin-protocol`        | 초대에 돌아올 운영자, 비활성 확인, 감사 대상                                                                                                      |
| `crates/admin-server/src/{config,main,http/*}.rs`                              | Google·digest 설정 제거, 경로 정리, Strict 흐름 쿠키                                                                                              |
| `apps/admin-web`                                                               | 로그인 화면(패스키 버튼·초대 코드 → 등록), 운영자 목록의 복귀 초대 대화상자, ko/en 문구                                                           |
| `deploy/admin/*`, `deploy/tests/*`                                             | compose·env 예시·DB 권한·배포/백업 스모크에서 Google과 신원 표 제거                                                                               |
| `examples/admin_fixture.rs`, `tests/e2e/admin`                                 | Google 대역 제거. 가상 authenticator가 실제로 저장한 패스키로 로그인                                                                              |
| 문서                                                                           | 설계23(403·감사 대상), 망 표, 운영 절차, 외부 입력, 백로그                                                                                        |

## 시험 장치의 한계

`webauthn-authenticator-rs`의 소프트웨어 키는 기기 저장 패스키와 빈 허용 목록을 지원하지 않는다. Rust 시험 도우미는 등록 옵션이 `residentKey: required`인지 먼저 단언한 뒤 이 키가 받을 수 있게 바꾸고, 기기가 기억할 credential ID와 사용자 식별자를 대신 보관한다. 로그인 때는 허용 목록이 비어 있고 `mediation`이 없는지 단언한 뒤 응답에 사용자 식별자를 넣는다. 실제 저장 패스키와 빈 허용 목록은 Chromium 가상 authenticator(`hasResidentKey: true`)를 쓰는 운영자 브라우저 시험이 확인한다.

## Red 확인

- 실DB 접근 시험 21개는 바꾼 시험을 먼저 돌렸을 때 모두 실패했다(초대 확인이 204가 아니라 Google 주소를 담은 200).
- 운영자 웹 단위 시험 11개(로그인 6, 복귀 초대 4, HTTP 1)가 구현 전에 실패했다.

## 운영 반영

업데이트 뒤 게임 스택의 migration과 `admin run --rm db-setup`을 실행한다(권한 파일이 지운 표를 더는 언급하지 않는다). 운영자와 패스키는 그대로라 같은 패스키로 바로 로그인한다. 진행 중이던 로그인 5분치만 사라진다. 옛 `admin_digest_keys`·`admin_google_client_secret` 파일과 `LIAR_ADMIN_GOOGLE_CLIENT_ID`는 지워도 된다.

## 실행한 검사 (로컬, 2026-12-27)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                       | 결과                                                                                                                                               |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build:admin`           | 통과                                                                                                                                               |
| 운영자 웹 단위                                                             | 129 통과                                                                                                                                           |
| 운영자 화면과 게임 웹 분리 검사                                            | 통과                                                                                                                                               |
| `cargo fmt`·`clippy -D warnings`                                           | 통과                                                                                                                                               |
| Rust workspace                                                             | 671 통과(Google 어댑터·digest 키 시험을 지워 줄었다)                                                                                               |
| 운영자 서버(실DB 포함) 커버리지 실행                                       | 100 통과. 규칙 98.61%·서비스 97.90%                                                                                                                |
| 게임 서버 실DB(`--ignored`, migration 연쇄를 여러 schema에 적용)           | 259 통과                                                                                                                                           |
| 새 DB에 migration 두 번 적용                                               | 통과                                                                                                                                               |
| 이전 버전 DB(Google 단계 행과 신원 행이 있는 상태)를 올린 뒤 한 번 더 적용 | 운영자·패스키·초대 유지, 진행 중 로그인 0, 신원 표와 옛 열 없음, 새 단계 제약                                                                      |
| 배포 단위                                                                  | 47 통과                                                                                                                                            |
| 운영자 브라우저 시험(가상 authenticator의 저장 패스키, 복귀 초대 포함)     | 13 통과                                                                                                                                            |
| 운영자 배포 스모크·백업 스모크                                             | 둘 다 PASS(콘솔 서버의 망에 바깥 연결 없음, 패스키 challenge의 rpId·빈 허용 목록, 시작 상한, 로그에 비밀값 없음, 복원 뒤 신원 표 없이 운영자 유지) |
| `validate_docs.py` / Mermaid / `git diff --check`                          | 333 / 74 통과·0 실패 / 통과                                                                                                                        |

게임 웹 코드는 바꾸지 않아 게임 브라우저 시험은 돌리지 않았다.

실제 기기의 패스키(지문·얼굴)와 실제 tailnet은 확인하지 않았다(P6).
