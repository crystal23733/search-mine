# #294 최신 develop 전체 E2E 회귀 검증

2026-12-23 22:57~23:04 (Asia/Seoul). 대상 제품 소스 `0b717bef41a0c51e47efd37f423b18e811cb7aba`(develop, #286/PR293 병합). M5, 사용자 전체 E2E 실행 지시. [README 실행 절차](../../README.md#테스트망-자동-검증)와 기존 [그래픽 검증282](282-signal-mines-art.md) 이후 전체 브라우저 회귀를 확인했다. GitHub Actions는 사용 중지 상태에서 로컬 실행했다.

## 결과

| 프로젝트 | 실행·통과 | 실패 | 건너뜀 | 재시도 통과 |
|---|---:|---:|---:|---:|
| chromium (PC) | 43/43 | 0 | 0 | 0 |
| mobile (Pixel 7 에뮬레이션) | 43/43 | 0 | 0 | 0 |
| offline-chromium | 7/7 | 0 | 0 | 0 |
| offline-mobile | 7/7 | 0 | 0 | 0 |
| measurement | 2/2 | 0 | 0 | 0 |
| auth (실제 PostgreSQL·HTTPS, 가상 제공자) | 70/70 | 0 | 0 | 0 |
| admin (실제 PostgreSQL·HTTPS, 가상 제공자/패스키) | 10/10 | 0 | 0 | 0 |
| 합계 | **182/182** | **0** | **0** | **0** |

공개 웹 묶음 70.42초, 인증 219.03초, 운영자 55.60초(Playwright JSON의 duration, 사전 빌드 제외). 전체 182건은 각각 첫 실행에서 통과했다. 암묵적 재시도나 이미 실행 중인 서버 재사용을 끄고 검사했다.

## 실행과 경계

- 독립 Git worktree에서 Yarn 4 immutable 설치, 토큰 검사, 고정 WASM 선언 검사 및 재빌드, 공개 web/운영자 web production build, 운영자와 공개 게임 번들 분리 검사 성공. `playwright.config.ts`, `playwright.admin.config.ts`의 전체 테스트 목록을 확인했다. 로컬 전용 구성에서 Corepack 사용, 고정 loopback 포트의 기존 서버 재사용 금지, 공개 2 workers/인증·운영자 1 worker, retries0으로 실행했다.
- 공개: `playwright test`(DATABASE_URL 미설정), 인증: `playwright test --project auth`, 운영자: `playwright test --config playwright.admin.config.ts`. 시험 PostgreSQL은 고유 Docker 컨테이너와 host loopback 54349, 새 DB에 `cargo run --locked -p liar-server --bin migrate` 적용. 운영자 fixture는 임시 별도 DB를 생성한다. 실제 서버 SQL/HTTP/WS·기존 localhost HTTPS 시험 키·가상 OAuth 제공자 및 WebAuthn을 사용했다. 실제 secret/계정 및 운영 DB를 사용하지 않았다. 종료 후 시험 컨테이너/포트 정리를 확인했다.
- 검증 범위: PC/mobile 숫자·그래픽·터치/키보드·8언어·광고/동의/공개 문서·PWA/오프라인 및 두 탭 업데이트, native/WASM 일치, OAuth/세션/계정/권리, 1:1·친구 대전·봇 배정·4인 공격/순위/재대결·재접속·장애 결과 복구, 공식 데일리/검증시간/순위/내 정보, 운영자 초대/패스키/역할/세션/감사/실시간·조회 화면 및 비밀 필드 경계. 현행 develop에 존재하는 테스트 전체를 실행했다.
- 결과 JSON과 성능 원본은 로컬 `review/e2e-2026-12-23/`에 보관했다. 개인/운영 비밀 및 시험 DB 데이터는 커밋에 포함하지 않는다.

## 성능 표본

개발 Mac의 Chromium에서 보드 변경 120회 표본을 각 환경에서 측정했다. CPU 렌더 호출과 requestAnimationFrame 간격을 구분한다.

| 환경 | CPU 렌더 p95/p99 | 프레임 간격 p95/p99 |
|---|---:|---:|
| Desktop Chrome (DPR 1) | 0.5/0.9ms | 16.7/16.8ms |
| Pixel 7 에뮬레이션 (device DPR 2.625, renderer cap2) | 0.5/0.7ms | 33.4/33.4ms |

측정 테스트 자체는 통과했지만 모바일 에뮬레이션의 60fps 목표는 달성하지 못했다. 실제 저사양 모바일·미니 PC·물리 네트워크 조건과 사용자의 체감은 #26/#27/#223에서 확인한다.

## 별도 출구

기존 자동 시험으로 실제 Google/Apple/카카오/네이버 계정이나 실제 Tailscale/Cloudflare 운영망, 실기기 PWA 설치, 물리 LAN 사용자 플레이, 운영 성능 및 광고 승인·표시를 증명하지 않는다. 아직 develop에 병합되지 않은 운영자 기능과 제재 안내 화면도 이 검증의 대상에 포함되지 않는다. 이번 요청은 전체 E2E 실행이며 제품 소스 변경, Docker 운영 배포 smoke 재실행, 전체 단위/실DB coverage 재실행은 수행하지 않았다. 기존 검증 및 실제 운영 출구는 각각 추적한다.
