# #332 의존성 보안 점검과 알려진 취약점 정리

[설계12 공급망과 운영](../design/12-security.md#공급망과-운영)이 요구한 `cargo audit`·`yarn npm audit --all --recursive`를 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)에 넣고, 2026-12-27 점검(develop 662fa8a)에서 나온 취약점을 정리한 기록이다. 요구 ID는 NFR02/05/08, 시나리오는 [TS30 의존성 점검 확장](../product/19-test-scenarios.md#ts30-의존성-점검-확장--332)이다.

## 처음 상태

| 점검 | 결과 |
|---|---|
| `cargo audit` | 취약점 11, 경고 3(관리 중단 chrono, unsound rustix, 철회된 pin-project-lite) |
| `yarn npm audit --all --recursive` | 18개 패키지. 브라우저에 실리는 production 의존성은 0 |

가장 위험했던 것:

- **게임 서버의 외부 TLS**: rustls 0.23.45·rustls-webpki·webpki-roots·webpki-root-certs(7건)는 OAuth 제공자와 통신할 때 쓰인다. 인증서 검증, 키 교환 하향, 신뢰하지 않게 된 중간 인증서 문제였다.
- **게임 웹 개발 서버**: vite 8.3.2의 "네트워크에 열린 개발 서버의 원격 코드 실행"(critical). README의 LAN 플레이테스트는 `vite --host <내부 IP>`로 개발 서버를 내부망에 연다. 같은 망의 기기가 개발 PC에서 코드를 실행할 수 있었다.

## 바꾼 것

| 대상 | 변경 | 고친 권고 |
|---|---|---|
| rustls 등 4종 | 버전 범위 안 갱신 (`cargo update -p`) | RUSTSEC-2026-0346~0349, 0381~0383 |
| pin-project-lite | 0.2.17(철회) → 0.2.19 | 철회 경고 |
| rustix | 1.1.5 → 1.1.6 (시험 전용 경로) | RUSTSEC-2026-0486 |
| libsqlite3-sys | 0.37 → 0.40 (sqlx의 선택 기능으로 lockfile에만 있고 빌드되지 않음) | RUSTSEC-2026-0459 |
| jsonwebtoken | 11.1.0 → 12.0.0 (`cargo remove` 뒤 버전 인자 없이 `cargo add`) | rsa 0.9 Marvin(RUSTSEC-2023-0071), crypto-bigint 0.5(0387), curve25519-dalek 4(0620) |
| vite (두 웹) | `yarn up vite` → 8.4.6 | 개발 서버 원격 실행 등 7건 |
| mermaid (문서 검사) | `yarn up mermaid` → 13.0.0 | katex·dompurify·es-toolkit |
| 그 밖의 전이 의존성 | `yarn up -R`로 각 상위 범위 안 최신 | cross-spawn·fast-uri·parse5·semver·serialize-javascript·terser·undici·tar(node-gyp 13.2) |

jsonwebtoken 12의 변경 중 우리 코드에 닿는 것은 시험의 `EncodingKey::from_secret`이 `Result`를 돌려주게 된 것 하나다. 나머지는 검증을 더 엄격하게 하는 수정이다(sub·iss·aud 형식 혼동, 모르는 critical 확장 거부, 빈 HMAC 키 거부). 제공자 ID 토큰은 RS256 공개키로 검증하고, Apple client secret은 ES256으로 서명하는 지금 동작은 그대로다.

## 남긴 예외

브라우저나 서버 배포물에 들어가지 않고, 빌드할 때 저장소 파일만 읽는 JS 도구다. 상위 패키지가 이미 최신이라 범위 안에서 고칠 수 없다. `.yarnrc.yml`의 `npmAuditIgnoreAdvisories`에 권고 ID로만 넣어서, 같은 패키지에 새 권고가 나오면 다시 실패한다. [#333](https://github.com/crystal23733/search-mine/issues/333)에서 2027-03-31까지 다시 본다.

| 패키지 | 경로 | 권고 ID | 판단 |
|---|---|---|---|
| css-what 6.2.2 | `@preact/preset-vite` → `vite-prerender-plugin` 0.5.14 → `node-html-parser` 6 → `css-select` 5 | 1252497·1252498·1252499 | 깊게 중첩된 선택자로 멈추게 하는 종류. 입력은 우리 사전 렌더 HTML이다 |
| domutils 3.2.2 | 같은 경로 | 1254456~1254460·1254538 | 깊게 중첩된 문서로 CPU·스택을 쓰게 하는 종류. 입력은 같다 |
| glob 11.1.0 | `vite-plugin-pwa` 2.0.0 → `workbox-build` 7.4.1 | 1250742 | 취소 신호 뒤에도 탐색이 이어지는 문제. 빌드 산출물만 훑는다 |
| minimatch 10.2.6 | glob 경유 | 1244623·1251034 | 공격자가 만든 패턴으로 느려지게 하는 종류. 패턴은 `vite.config.ts`에 고정돼 있다 |

Rust는 예외가 없어 `.cargo/audit.toml`을 만들지 않았다. 경고로 남은 **chrono 0.4.45 관리 중단**(RUSTSEC-2026-0543)은 취약점이 아니다. `liar-core`·`liar-server`가 직접 쓰고 대체는 코어 날짜 계산과 재현성에 닿으므로 #333에서 따로 정한다.

## 실행한 검사

2026-12-27, macOS 개발 PC, 시험용 PostgreSQL 18 컨테이너(`tests/compose.postgres.yml`). GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `cargo audit` | 취약점 0, 허용 경고 1(chrono 관리 중단) |
| `yarn npm audit --all --recursive` | "No audit suggestions"(예외 12건 적용) |
| `cargo fmt --check`·`cargo clippy --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 676 통과, 0 실패. DB가 필요한 307개는 여기서 건너뛰고 아래 실DB·coverage 단계(`--ignored`·`--include-ignored`)에서 실행 |
| wasm32 `cargo check`·`export-types --check`·`export-admin-types --check` | 통과 |
| migrate·`cargo test -p liar-server --test postgres -- --ignored` | 259 통과 |
| 인증 coverage(`check_auth_coverage.py`) | 도메인 96.95~100%, 서버 전체 93.32% |
| 운영자 coverage(`check_admin_coverage.py`) | 규칙 98.66%, 서비스 97.96% |
| `yarn wasm:build`·`fixtures:check`·`tokens:check`·`format:check`·`lint`·`typecheck` | 통과 |
| `yarn test` | 게임 585, 운영자 138 통과 |
| `yarn test:worker-probe`·`test:native-worker-trace`·`test:worker-server` | 통과 |
| `yarn build`·`yarn build:admin`·`check-operator-separation.mjs --require-builds` | 통과(precache 179개 2905KiB) |
| `yarn test:e2e` | 176 통과 |
| `yarn test:e2e:admin` | 13 통과(실제 운영자 API·DB·가상 패스키) |
| `python3 -m unittest discover -s deploy/tests -p "test_*.py"` | 47 통과 |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .`(mermaid 13) | 통과, Mermaid 74개 실패 0 |
| `python3 deploy/tests/smoke.py --browser` | PASS: 제한 빌드, DB·권한, 32개 공개 문서, Chromium, Google 모드 합성 SDK, 인증 WS 프록시, Docker 종료 |
| `python3 deploy/tests/admin_smoke.py` | PASS: 두 스택 분리, 연결 허용·거절, DB 역할, 콘솔 헤더·API, 첫 owner 코드·패스키 challenge·로그인 한도 |

## 실행하지 않은 것

- 미니 PC와 실제 Cloudflare·OAuth 제공자 연결. 이번 변경으로 바뀐 rustls·jsonwebtoken은 시험 제공자 대역과 위 시험으로만 확인했다. 실제 제공자 왕복은 #42에서 본다.
- LAN 플레이테스트 기기에서 vite 8.4.6 개발 서버를 직접 열어 보는 것. 개발 서버 자체는 위 브라우저 시험이 매번 띄운다.
