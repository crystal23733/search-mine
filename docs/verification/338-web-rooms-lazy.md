# #338 게임 웹 방 화면 지연 로드와 응답 읽기·숫자 형식 중복 정리

2026-12-27 운영자·게임 웹 점검의 보완점이다. 요구 ID는 NFR01·NFR03, 시나리오는 [TS27 첫 화면 묶음 확장](../product/19-test-scenarios.md#ts27-첫-화면-묶음-확장--338)이다. 설명은 [설계13 클라이언트](../design/13-performance.md#클라이언트)에 있다.

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `App.tsx`·`pages/GameRoute.tsx` | `/rooms`를 다른 게임 화면과 같이 `GameRoute`로 읽는다. 정적 import를 없앴다. 읽는 동안은 "다인전 방" 제목과 준비 중 안내를 보인다. 경로→화면·제목·읽기 함수를 중첩 삼항식 세 벌 대신 표 하나(`SCREENS`·`GAME_PATHS`)로 정리했다 |
| `services/json-response.ts` | 모든 실패를 `JsonResponseFailure`로 알린다. 새 코드 `interrupted`(읽는 도중 끊김)를 더했고, 잘못된 JSON·UTF-8은 원래 오류 대신 `malformed`로 알린다 |
| `services/auth/http.ts` | 따로 있던 응답 읽기(크기 상한·조각 합치기·JSON 해석) 코드를 `readJsonResponse`로 바꿨다. `interrupted`·`cancelled`는 다시 시도할 수 있는 `AuthConnectionError`로, 나머지는 `auth_unavailable`로 바꾼다 |
| `services/number-format.ts` (새 파일) | 언어·옵션별 `Intl.NumberFormat`을 한 번 만들어 다시 쓴다. 화면 16개 파일의 19곳이 이것을 쓴다 |

다른 `readJsonResponse` 호출부(service-status·privacy·me·daily·rooms)는 바꾸지 않았다. service-status·privacy·me·daily는 오류 종류와 상관없이 같은 실패로 처리한다. rooms는 `unavailable`만 따로 보고 나머지는 `malformed`로 처리하므로, 예전 원래 오류와 새 `interrupted`·`malformed`가 같은 결과가 된다.

## 첫 화면 JS 측정

`yarn build` 뒤 `dist/index.html`의 module script와 modulepreload 파일을 gzip(-9)으로 합한 값이다. 같은 PC·같은 develop(18780d9)에서 바꾸기 전과 후를 쟀다.

| | 파일 수 | gzip |
|---|---|---|
| 바꾸기 전 | 23 | 81,326 bytes (79.4KiB) |
| 바꾼 뒤 | 18 | 68,355 bytes (66.8KiB) |

첫 화면에서 빠진 파일은 `MatchLayout`·`ReportButton`·`ServiceBlockNote`·`CompactCombatHud`·`AttackEffect`·`invitation`·`presentation` 등이다. 예산은 200KiB다. 묶음 이름은 Rollup이 그 묶음의 첫 모듈로 정하므로, 바꾼 뒤의 `number-format` 묶음(약 6KB)은 예전 `Card` 묶음(5,939 bytes) 자리의 공통 모듈 묶음이다. precache는 179개(2,904.96KiB)에서 184개(2,875.69KiB)가 됐다. 방 화면 파일 `RoomsPage-*.js`는 precache 목록에 있다.

## Red → Green

| 시험 | Red(바꾸기 전) | Green |
|---|---|---|
| `app-rooms-lazy.test.tsx` | 홈을 열기 전에 방 화면 모듈이 이미 1번 읽힘 | 홈에서는 0번, `/rooms`에서 준비 중 안내 뒤 방 화면이 보이고 1번 |
| `json-response.test.ts` | 잘못된 JSON이 `SyntaxError`, 끊긴 본문이 `TypeError`로 새어 나감 | 모두 `JsonResponseFailure`(`malformed`·`interrupted`) |
| `number-format.test.ts` | 모듈 없음 | 같은 언어·옵션은 같은 형식기, 8언어 결과가 `Intl`과 같음 |

`auth/http.test.ts`에 바꾸기 전 동작을 지키는 시험을 더했다. 잘못된 JSON·잘못된 UTF-8·JSON이 아닌 답·너무 큰 답은 `AuthConnectionError`가 아닌 `auth_unavailable`이고, 읽는 중 호출자가 그만두면 `AuthConnectionError`다. 바꾸기 전 코드에서도 7개 모두 통과했다. 처음 쓴 취소 시험은 바꾸기 전 코드에서도 멈췄다. 잠긴 본문을 `cancel()`로 끊으려 했기 때문이다. 실제 fetch처럼 본문 스트림에 오류를 내도록 고쳤다.

## 실행한 검사

2026-12-27, macOS 개발 PC. GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `yarn format:check`·`yarn lint`·`yarn typecheck` | 통과 |
| `yarn test` | 게임 웹 592(새 7개), 운영자 웹 138 통과 |
| `yarn build` | 통과, precache 184개 |
| `yarn test:worker-probe`·`yarn test:native-worker-trace` | 통과 |
| 새 시험 DB에 `migrate` 뒤 `DATABASE_URL=… yarn test:e2e` | 176 통과(로그인·온라인·방 포함). 같은 실행 중에 리팩터를 넣었던 첫 실행은 멈추고 새 DB로 처음부터 다시 실행했다 |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: Rust 검사(Rust 변경 없음), 운영자 E2E·빌드(운영자 웹 변경 없음), 배포 smoke(nginx 변경 없음, 정적 파일만 바뀜), 의존성 감사(lockfile 그대로).

## 실행하지 않은 것

- 실제 저사양 휴대폰에서 첫 화면 LCP 측정. #26 범위다.
