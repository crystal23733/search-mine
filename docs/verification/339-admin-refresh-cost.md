# #339 운영자 콘솔 새로고침 비용: 숨은 탭·신규 가입 수 인덱스·글꼴

2026-12-27 운영자·게임 웹 점검의 보완점이다. 요구 ID는 NFR03·NFR04, 시나리오는 [TS48 운영자 콘솔 새로고침 비용 확장](../product/19-test-scenarios.md#ts48-운영자-콘솔-새로고침-비용-확장--339)이다. 설계는 [설계23 화면](../design/23-operator-console.md)의 대시보드 설명에 먼저 넣었다.

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `apps/admin-web/src/services/visibility.ts` (새 파일) | 탭이 보이는지 알려 주는 `Visibility` port와 `document` 구현 |
| `apps/admin-web/src/ui/useResource.ts` | `useRefresh`가 숨은 탭에서는 10초 새로고침을 건너뛰고, 다시 보이면 바로 한 번 백그라운드로 읽는다. 화면을 떠나면 타이머와 보이기 구독을 함께 끊는다 |
| `apps/admin-web/src/main.tsx` | 같은 `Visibility`로 탭이 다시 보일 때 세션을 확인한다(기존 동작, 직접 쓰던 `document` 대신) |
| `migrations/202612270003_auth_account_created_index.sql` (새 파일) | `auth_accounts(created_at)` 인덱스 |
| `apps/admin-web/woff2-only.ts` (새 파일)·`vite.config.ts` | Vite CSS 단계보다 먼저 Fontsource CSS에서 woff 대체 주소를 지워, woff 파일이 빌드에 들어가지 않게 한다 |
| `deploy/admin/Dockerfile.dockerignore` | 운영 이미지 빌드에 `woff2-only.ts`를 넣는다 |
| `scripts/check-operator-separation.mjs` | 운영자 빌드에 `.woff` 파일이나 CSS의 woff 주소가 있으면 실패 |

## 글꼴을 고른 이유

운영자 화면 CSS는 400(7곳)·600(18곳)·700(13곳) 굵기를 모두 쓴다. 그래서 굵기는 빼지 않았다. 한글 글꼴은 굵기마다 글자 범위로 나뉜 `@font-face` 94개(세 굵기와 고정폭 글꼴을 합쳐 284개)다. CSS 크기의 대부분은 그 글자 범위 목록이다. Fontsource CSS 다섯 개로 먼저 쟀다.

| 방법 | CSS gzip |
|---|---|
| 지금 그대로 | 41,201 bytes |
| woff2만 | 40,051 bytes |
| woff2만·주석 제거 | 38,934 bytes |

굵기를 빼거나 화면 글자만 남기는 하위 집합은 화면 모양이 바뀌거나 이용자 닉네임 글자가 다른 글꼴로 보이므로 하지 않았다. 패스키를 쓰는 브라우저는 모두 woff2를 읽으므로, 내려받지 않는 woff 대체 파일만 뺐다.

실제 빌드(`yarn workspace @liar/admin-web build`)에서 플러그인을 뺀 것과 넣은 것:

| | CSS | CSS gzip | `dist/assets` | woff / woff2 파일 |
|---|---|---|---|---|
| 전 | 188.50kB | 53.96kB | 7.8MB | 284 / 284 |
| 후 | 167.99kB | 49.97kB | 4.2MB | 0 / 284 |

JS는 두 빌드 모두 195.16kB(gzip 56.55kB)다. 점검 때 기록(195KB, gzip 56.5)과도 같다.

## Red → Green

| 시험 | Red(바꾸기 전) | Green |
|---|---|---|
| `reads.test.tsx` 숨은 탭 | 숨긴 30초 동안 대시보드를 3번 읽음 | 0번, 다시 보이면 바로 1번(백그라운드), 10초 뒤 2번째 |
| `reads.test.tsx` 화면 떠남 | 새 시험(구독 해제 확인) | 보이기가 바뀌어도 읽지 않음 |
| `lookup.rs` 신규 가입 수 실행 계획 | 순차 읽기를 꺼도 `Seq Scan on auth_accounts` | `auth_accounts_created_at` 인덱스 사용 |
| `woff2-only.test.ts` | 모듈 없음 | woff 대체만 지우고 Fontsource 밖 CSS는 그대로 |
| `check-operator-separation.mjs` | 기존 빌드에서 woff 파일 284개와 CSS 1개로 실패 | 통과 |

`services.test.ts`에 `documentVisibility`가 `visibilitychange`를 따르고 구독을 끊으면 더 부르지 않는 시험을 더했다.

실행 계획 시험은 시험 DB의 계정 표가 작아 PostgreSQL이 순차 읽기를 고르는 것을 막으려고 `SET LOCAL enable_seqscan = off`로 "인덱스로 답할 수 있는지"를 본다. 실제 운영 DB에서 어느 쪽을 고를지는 계정 수에 따라 PostgreSQL이 정한다.

## 실행한 검사

2026-12-27, macOS 개발 PC. GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `yarn format:check`·`yarn lint`·`yarn typecheck` | 통과 |
| `yarn test` | 게임 웹 592, 운영자 웹 143(새 5개), 운영자 웹 줄 커버리지 95.91% |
| `cargo fmt --all --check`·`cargo clippy --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 685 통과, DB 시험 308개는 따로 |
| `migrate` 뒤 `cargo test --locked -p liar-server --test postgres -- --ignored` | 259 통과(새 migration 포함) |
| 운영자 `cargo llvm-cov … -- --include-ignored`·`scripts/check_admin_coverage.py` | 109 통과, 규칙 98.66%·서비스 97.96% |
| `yarn build:admin` | 통과, 분리·woff 검사 통과 |
| `yarn test:e2e:admin` | 13 통과 |
| `python3 -m unittest discover -s deploy/tests -p "test_*.py"` | 55 통과 |
| `python3 deploy/tests/admin_smoke.py` | PASS. 바뀐 허용 목록으로 운영 이미지를 빌드하고 콘솔 페이지·헤더·API·패스키 시작을 nginx로 확인 |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: 게임 E2E·빌드(게임 웹 변경 없음, migration은 서버 실DB 시험이 확인), 게임 배포 smoke(게임 nginx·이미지 변경 없음), 의존성 감사(lockfile 그대로).

## 실행하지 않은 것

- 실제 운영 DB 크기에서의 실행 계획과 대시보드 응답 시간. 실제 tailnet에서의 확인은 #341(P6) 범위다.
