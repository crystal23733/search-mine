# #337 게임 서버 응답 헤더와 요청 제한기 중복 정리

2026-12-27 운영자·게임 웹 점검의 보완점이다. 게임 서버(`crates/server`)의 같은 코드를 하나로 모으고, 요청 제한기가 요청마다 표 전체를 훑던 비용을 줄였다. 요구 ID는 NFR01·NFR02, 시나리오는 [TS21 요청 제한기 정리 확장](../product/19-test-scenarios.md#ts21-요청-제한기-정리-확장--337)이다. 설명은 [설계12 인증·입력 한도](../design/12-security.md#인증입력-한도-제안)에 있다.

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `src/response_headers.rs` (새 파일) | `no_store` 미들웨어와 `api_headers`(Cache-Control·`Referrer-Policy: no-referrer`·nosniff). auth·lobby·daily·results·consent·me·events·reports의 같은 함수 8벌과 service-status의 같은 헤더 코드를 이것으로 바꿈 |
| `src/request_rate.rs` (새 파일) | 세션·계정별 초당 상한 `RequestRate`(초당 상한·보관 초·용량을 설정으로 받음). 오래된 키는 초가 바뀔 때만 정리 |
| `src/results/rate.rs` | `ResultRate`는 `RequestRate`(초당 20회·60초 보관)를 감싸고 오류를 `ResultError`로 바꾸기만 함 |
| `src/reports/rate.rs` | `ReportRate` 구조체 대신 `report_rate()`(초당 5회·현재 초만 보관) |
| `src/lobby/http_rate.rs` | 초가 바뀔 때만 정리. 공개 방 목록도 같은 `advance`를 거쳐, 목록이 시각을 먼저 옮겨도 만료 키가 정리됨 |
| `src/auth/start_rate.rs` (새 파일) | 로그인 시작·callback 5분 창 상한을 `http.rs`에서 꺼냄. 같은 초에는 한 번만 정리 |

응답 헤더 값, 붙는 경로, 각 상한 값, 용량 초과·시계 역행 때의 거절은 바꾸지 않았다. WebSocket 업그레이드 응답(`online/ws.rs`)은 원래 `Cache-Control`만 붙여 그대로 두었다.

## 같은 동작임을 확인한 근거

시각을 초 단위로 세므로 같은 초에 다시 정리해도 지울 것이 없다. 그래서 초가 바뀔 때만 정리해도 답이 같다. 이것을 시험으로 확인했다. 이전 방식(요청마다 정리)을 그대로 옮긴 모델과 새 제한기에 같은 요청 5000개(대부분 같은 초, 가끔 앞으로, 드물게 시계 역행)를 보내 보관 1·3·60초에서 모든 답이 같았다.

## Red → Green

| 시험 | Red(요청마다 정리) | Green |
|---|---|---|
| `request_rate` 정리 횟수(3초 동안 요청 600개) | 정리 600번 | 3번 |
| `lobby::http_rate` 정리 횟수(3초 동안 요청 63개) | 60번 | 3번 |
| `auth_start_rate` 정리 횟수(3초 동안 요청 300개) | 300번 | 3번 |
| 공개 방 목록이 시각을 옮긴 뒤의 만료 키 | 새 시험 | 통과. 목록이 정리 없이 시각만 옮기면 실패하는 경우를 막음 |

바꾸기 전 동작을 지키려고 인증·동의·내 정보·이벤트·신고·서비스 상태 HTTP 시험에 `Referrer-Policy`·nosniff 확인을 더했다(기존에는 결과·데일리·로비만 확인). 바꾸기 전 코드에서도 통과했다.

## 실행한 검사

2026-12-27, macOS 개발 PC. GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all`·`cargo clippy --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --workspace` | 685 통과(새 9개 포함), DB 시험 307개는 이 단계에서 제외 |
| `migrate` 뒤 `cargo test --locked -p liar-server --test postgres -- --ignored` | 259 통과 |
| `cargo llvm-cov -p liar-server --tests -- --include-ignored`·`scripts/check_auth_coverage.py` | 745 통과. 도메인별 96.95~100%, 서버 전체 93.31%. 바꾼 제한기·헤더 파일 7개는 모두 100% |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: 웹·E2E·배포 smoke(HTTP 응답 헤더와 상한 값이 같고, 응답은 Rust HTTP 시험이 확인함), 운영자 커버리지(`crates/admin-server` 변경 없음), 의존성 감사(lockfile 그대로).

## 실행하지 않은 것

- 실제 부하에서 잠금 시간 측정. 미니 PC 부하 측정은 #26 범위다.
