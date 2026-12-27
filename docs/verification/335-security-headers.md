# #335 보안 응답 헤더: HSTS·COOP·Permissions-Policy

[ADR0115](../adr/0115-security-response-headers.md)와 [설계12 보안 응답 헤더](../design/12-security.md#보안-응답-헤더)를 게임 nginx와 운영자 nginx에 적용한 기록이다. 요구 ID는 NFR02, 시나리오는 [TS20 보안 응답 헤더 확장](../product/19-test-scenarios.md#ts20-보안-응답-헤더-확장--335)이다.

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `deploy/render-nginx.mjs` | `$strict_transport_security`(공개 origin이 있을 때만 `max-age=31536000`, 없으면 빈 값)와 `$cross_origin_opener_policy`(기본 `same-origin`, Google 모드 광고 문서 24개만 `same-origin-allow-popups`) map 생성 |
| `deploy/nginx.conf` | `server` 블록에 HSTS·COOP·Permissions-Policy(기기·센서·결제 13종 `()`) 추가 |
| `deploy/admin/admin-nginx.conf` | HSTS·COOP `same-origin`·Permissions-Policy(13종 + 패스키 둘과 `clipboard-write`를 `(self)`) 추가. `access_log off` 주석을 지금 이유(접속 주소와 본 이용자·매치 ID를 남기지 않음)로 고침 |
| `scripts/start-admin-fixture.mjs` | 배포 설정에서 CSP와 함께 COOP·Permissions-Policy도 읽어 보낸다. HSTS는 보내지 않는다(localhost 모든 포트 고정 방지) |
| 시험 | `deploy/tests/test_security_headers.py` 새로 만듦. `smoke.py`·`admin_smoke.py`·`browser.mjs`·`google-browser.mjs`·운영자 E2E에 확인 추가 |

빈 값 변수의 헤더를 nginx가 보내지 않는지는 같은 `nginx/nginx-unprivileged:stable-alpine` 이미지로 먼저 확인했다(빈 값 경로는 헤더 없음, 값이 있는 경로는 헤더 있음).

## Red → Green

| 시험 | Red(헤더 추가 전) | Green |
|---|---|---|
| `test_security_headers.py` 8개 | 8개 모두 실패: map·헤더 없음, 주석에 `callback` 남음 | 8개 통과 |
| 다른 출처 창 확인(`browser.mjs`와 같은 절차를 로컬 nginx에 실행) | `opener` 유지, 여는 쪽에서 `closed=false`, 위치·카메라·마이크 `prompt` | `opener=null`, `closed=true`, 세 기능 `denied`, `clipboard-write`는 `prompt`(막지 않음) |
| 운영자 E2E 초대 코드 복사 | 새로 추가한 확인 | 복사 알림과 클립보드 내용이 코드와 같음 |

## 실행한 검사

2026-12-27, macOS 개발 PC. GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `python3 -m unittest discover -s deploy/tests -p "test_*.py"` | 55 통과(새 8개 포함) |
| `python3 deploy/tests/smoke.py --browser` | PASS. 문서·API 응답의 세 헤더(각 한 번), Chromium의 다른 출처 창 분리와 위치·카메라·마이크 거절, Google 모드 광고 문서 `same-origin-allow-popups`·개인 문서 `same-origin` |
| `python3 deploy/tests/admin_smoke.py` | PASS. 콘솔 페이지와 API의 세 헤더(각 한 번), 패스키·복사 `(self)` |
| `yarn test:e2e:admin` | 13 통과. 같은 COOP·Permissions-Policy에서 패스키 로그인·등록·재인증과 초대 코드 복사 |
| `yarn format:check`·`yarn lint`·`yarn typecheck` | 통과 |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: Rust 검사·`yarn test`·`yarn test:e2e`·웹 빌드(제품 코드와 Vite 설정은 바꾸지 않음. 게임 E2E는 nginx가 아니라 Vite 서버를 쓴다), 의존성 감사(lockfile 그대로, 같은 날 #332에서 실행), `backup_smoke.py`·`ledger_smoke.py`(백업·원장 무관).

## 실행하지 않은 것

- 실제 도메인·Cloudflare를 거친 HSTS 응답(#24). 시험의 nginx는 http loopback이라 브라우저가 HSTS를 기억하지 않는다. 헤더 값만 확인했다.
- 실제 AdSense 태그에서 광고 클릭 새 창(#147). Google 모드는 합성 SDK로 헤더 값만 확인했다.
- 실제 기기 패스키와 실제 tailnet(P6). 운영자 시험은 가상 패스키다.
