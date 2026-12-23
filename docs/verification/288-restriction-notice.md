# #288 이용자 제한 안내와 정책 반영 전 비활성

[설계23 이용자 제한 안내](../design/23-operator-console.md#제재와-기록-관리-fr21)와 FR21·TS49의 이용자 쪽 구현 기록이다. #286이 게임 서버에서 정지된 계정의 진입을 거절하게 했고, 이 이슈는 그 거절을 8언어 안내로 보이고, 정책 문구 초안과 운영에서 명령을 켜는 절차를 남긴다.

## 만든 것

| 위치                                              | 역할                                                                                                                                                                                                                                             |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `apps/web/src/services/restriction.ts`            | `restriction` 엄격 해석(종류·사유·필드), `AccountRestricted` 실패, 이용자 언어·기기 시간대의 종료 시각                                                                                                                                           |
| `apps/web/src/services/{online,rooms,daily}`      | 로비 403 `account_restricted`, 방 403 `restricted`, 데일리 403 `account_restricted`만 제한으로 읽는다. 다른 상태 코드나 모양이 틀리면 지금처럼 일반 오류다. 세 컨트롤러 상태에 `restriction`을 둔다. 다시 시작·다음 명령·다른 상태가 오면 지운다 |
| `apps/web/src/ui/organisms/RestrictionNotice.tsx` | 제목, 요약(`role="alert"`), 종류·종료·사유 목록, 계속 쓸 수 있는 것, 이의 제기 문의, 로컬 연습·내 정보·약관 링크                                                                                                                                 |
| `apps/web/src/pages`                              | 빠른 대전·친구 방(`OnlineEntry`), 다인 방(`RoomsPage`), 공식 데일리(`OfficialDailyPage`)가 일반 오류 대신 안내를 보인다                                                                                                                          |
| `apps/web/src/locales/*/common.json`              | 8언어 `restriction.*` 16개                                                                                                                                                                                                                       |
| `crates/server/examples/auth_fixture.rs`          | 시험 전용 `/__fixture/suspension`: 닉네임이 하나뿐인 계정에 3일 정지를 넣거나 해제한다                                                                                                                                                           |
| `docs/workflow/sanction-policy-draft.md`          | 개인정보 처리방침·약관 제재 문구 초안(ko·en), 반영 순서                                                                                                                                                                                          |
| `deploy/compose.yml`, `deploy/.env.example`       | `LIAR_OPS_COMMANDS: ${LIAR_OPS_COMMANDS:-disabled}`. 예시 환경파일에도 `disabled`                                                                                                                                                                |
| `docs/workflow/container-deployment.md`           | "제재 명령 켜기" 절: 조건 세 가지, 환경파일 변경, 서버만 다시 만들기, 확인과 되돌리기                                                                                                                                                            |

## 시나리오와 시험

| 시험                                                                                        | 확인 내용                                                                                                                                                                                               |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `apps/web/src/services/restriction.test.ts`                                                 | 엄격 해석(모르는 종류·사유, 음수 시각, `operator`·`memo` 필드 거절), ko·en·ja 종료 시각 모양, 로비·방·데일리 클라이언트가 정해진 상태 코드와 모양에서만 `AccountRestricted`를 던지고 나머지는 일반 오류 |
| `services/online/controller.test.ts`                                                        | 거절된 대기열이 `account_restricted`와 제한을 보관하고, 다시 시작하면 지운다                                                                                                                            |
| `services/rooms/controller.test.ts`                                                         | 거절된 방 명령은 제한만 보이고 다시 시도 버튼을 두지 않으며, 다음 명령이 지운다                                                                                                                         |
| `services/daily/official.test.ts`                                                           | 시작 거절은 보드 없이 제한을, 제출 거절은 후보를 보류로 남긴 채 제한을 보이고, 다시 제출해 성공하면 지운다                                                                                              |
| `ui/organisms/restriction-notice.test.tsx`                                                  | 8언어 각각 제목·요약·종류·종료·사유 문구와 언어별 링크 주소, 운영자·메모 없음. 영구 정지는 "해제 전까지", 사유 네 개가 서로 다른 문구                                                                   |
| `pages/official-daily.test.tsx`                                                             | 공식 데일리 시작이 거절되면 일반 오류 문구와 보드 없이 안내 영역이 보인다                                                                                                                               |
| `tests/e2e/helpers/restriction.ts` (실제 게임 서버·PostgreSQL·HTTPS, Chromium 360px 한국어) | 3일 정지된 계정이 빠른 대전과 공식 데일리에서 안내를 본다. 가로 스크롤 없음, Tab·Shift+Tab으로 세 링크 이동, Enter로 로컬 연습 이동. 해제 뒤 같은 계정이 공식 데일리 보드를 연다                        |
| `deploy/tests/smoke.py`                                                                     | 기본 설정은 `disabled`, 환경파일에 `enabled`를 쓰면 `enabled`로 풀린다                                                                                                                                  |

## Red 확인

- `restriction.test.ts`는 구현 전에 써서 모듈 없음으로 실패를 확인했다.
- 컨트롤러 시험 세 개와 화면 시험은 구현과 같은 변경에서 썼다. 공식 데일리 화면 시험은 안내를 잠시 뺀 상태에서 실패하는 것을 확인했다.
- 온라인 컨트롤러 시험은 처음에 오류 상태에서 다시 참가하는 흐름으로 써서 실패했다. 오류 상태에서는 "대전 상태 확인"으로 다시 시작해야 한다는 실제 흐름에 맞춰 시험을 고치고, 다시 시작할 때 제한을 지우도록 했다.

## 실행한 검사 (로컬, 2026-12-23)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                                        | 결과                                                                                                                                         |
| ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `yarn format:check`, `lint`, `typecheck`, `types:check`                                     | 통과                                                                                                                                         |
| `yarn test`                                                                                 | 웹 511(새 18), 운영자 97 통과. 기존 광고 무차단·동의 시험 포함                                                                               |
| `yarn build`, `build:admin`, 운영자 분리 검사                                               | 통과                                                                                                                                         |
| 전체 Playwright (새 시험 DB에 migration 뒤, `DATABASE_URL` 지정)                            | 173 통과: chromium 43, mobile 43, offline 7+7, measurement 2, auth 71(새 1). 운영자 화면은 바뀌지 않아 `test:e2e:admin`은 다시 돌리지 않았다 |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과. ts-rs 경고 6개는 기존 `liar-protocol`의 것 그대로                                                                                      |
| `cargo test --locked --workspace`                                                           | 612 통과                                                                                                                                     |
| wasm 검사, 두 TS 타입 내보내기 `--check`                                                    | 통과                                                                                                                                         |
| `cargo test -p liar-admin-server -- --include-ignored`                                      | 71 통과                                                                                                                                      |
| 코어 커버리지                                                                               | 96.95%                                                                                                                                       |
| `deploy/tests` 단위 시험                                                                    | 47 통과                                                                                                                                      |
| `smoke.py --browser`, `admin_smoke.py`                                                      | 게임 배포 PASS(기본 `disabled`, 환경파일 `enabled` 확인 포함), 운영자 배포 PASS                                                              |
| `python3 scripts/validate_docs.py`, Mermaid 검사, `git diff --check`                        | 통과                                                                                                                                         |

게임 서버 코드는 바꾸지 않아(시험 서버 예제만 추가) 게임 서버·운영자 커버리지는 다시 재지 않았다.

## 남은 일 (사용자)

- 정책 문구 초안의 법률 검토, 보존 기간·처리 근거·회신 기한 확정, 8언어 번역과 `public-site.json` 반영.
- 그 뒤 [제재 명령 켜기](../workflow/container-deployment.md#제재-명령-켜기) 절차로 운영 환경파일에서 켠다. 그 전까지 콘솔의 명령은 "명령 기능이 꺼져 있다"는 거절로 끝난다.
- 실제 화면 낭독기(VoiceOver·TalkBack)로 읽어 보는 확인은 하지 않았다. 브라우저 시험은 역할·이름·초점 이동만 확인한다.
