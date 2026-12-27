# #347 관리 중단된 chrono를 jiff로 바꾸기

#333의 세 번째 인수 조건이다. 요구 ID는 NFR02·NFR08, 시나리오는 [TS30 날짜 라이브러리 교체 확장](../product/19-test-scenarios.md#ts30-날짜-라이브러리-교체-확장--347)이다. 결정은 [ADR0117](../adr/0117-date-library-jiff.md)에 먼저 적고 [설계12 공급망](../design/12-security.md#공급망과-운영)과 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)를 고쳤다.

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `crates/core/Cargo.toml`·`crates/server/Cargo.toml` | chrono를 빼고 jiff 1.1.1(`default-features = false, features = ["std"]`)을 `cargo add`로 넣음 |
| `crates/core/src/daily.rs` | 모양을 확인한 연·월·일 숫자를 `jiff::civil::Date::new`로 확인. 연도 1 미만 거절은 그대로 |
| `crates/server/src/calendar.rs` (새 파일) | 1970-01-01부터 센 날짜로 UTC 날짜·자정 시각·날짜 더하기 |
| `crates/server/src/events/policy.rs` | `UtcDay` 안의 값을 jiff `Date`로 바꾸고 `plus_days`·`minus_days`·`is_monday`·`week_start`·`Display`를 둠. 13개월 뒤 만료는 jiff의 달 더하기 |
| `events/aggregates.rs`·`metrics.rs`·`pg_aggregates.rs`·`pg_metrics.rs`·`daily/service.rs` | chrono를 직접 부르지 않고 위 메서드를 씀 |
| `.cargo/audit.toml` (새 파일) | lockfile에만 남은 chrono 경고(RUSTSEC-2026-0543) 하나의 예외. 근거·확인 명령·기한 2027-03-31·#333 |
| 시험 4개 파일 | 날짜 고정 시험 추가, 시험 안의 chrono 사용을 `UtcDay`로 바꿈 |

## 바꾸며 알게 된 것

- **jiff의 시각 범위**: jiff `Timestamp`는 어느 시간대로 바꿔도 9999년 안에 머물도록 UTC 9999-12-30 22:00 근처에서 끝난다. 그래서 `MAX_EVENT_TIMESTAMP`(9999-12-31 23:59:59)를 `Timestamp`로 바꾸면 실패한다. 먼저 넣은 고정 시험이 이 차이를 잡았다. 날짜는 1970-01-01부터 센 일수로 계산해(`calendar.rs`) 지금 범위를 그대로 지켰다.
- **lockfile에 남는 chrono**: 바꾼 뒤 `cargo tree -i chrono --workspace --all-features --target all -e all`은 아무것도 출력하지 않는다. 하지만 `Cargo.lock`에는 chrono가 남는다. webauthn-rs가 쓰는 serde_with 3.25.0이 `std = [..., "chrono_0_4?/std"]` 같은 약한 기능으로 chrono를 적어 두고, Cargo는 아무도 켜지 않은 이런 선택 의존성도 lockfile에 기록한다. serde_with에 켜진 기능은 `alloc`·`base64`·`default`·`macros`·`std`뿐이다. `cargo audit`은 lockfile만 읽으므로 이 경고 하나를 예외로 두고, 빌드에 없음은 위 `cargo tree` 명령으로 확인한다.
- **커버리지 자료**: 처음 잰 코어 커버리지가 94.30%로 나왔다. 이전 `cargo llvm-cov` 실행의 자료가 섞여 바뀐 `daily.rs`가 두 벌로 세어졌기 때문이다. `cargo llvm-cov clean --workspace` 뒤 다시 쟀다. 아래 수치는 모두 비운 뒤의 값이다.

## Red → Green

| 확인 | 바꾸기 전 | 바꾼 뒤 |
|---|---|---|
| `cargo tree -i chrono --workspace --all-features --target all -e all` | `liar-core`·`liar-server` | 빈 출력 |
| `cargo audit --deny warnings` | RUSTSEC-2026-0543로 실패 | 근거·기한을 적은 예외 1건으로 통과 |
| 코어 날짜 고정 시험(`daily_dates_follow_the_gregorian_calendar_and_keep_their_seeds`) | chrono에서 통과(먼저 고정) | jiff에서 통과, seed 세 개 그대로 |
| 서버 날짜 고정 시험(`event_policy`·`aggregate_model` 추가분) | chrono에서 통과(먼저 고정) | jiff에서 통과(events 32개) |

## 크기

`yarn wasm:build`의 `apps/web/public/core/liar_wasm_bg.wasm`, gzip -9.

| | 크기 | gzip |
|---|---|---|
| 바꾸기 전(chrono) | 527,718 B | 194,384 B |
| 바꾼 뒤(jiff) | 492,813 B | 182,474 B |

gzip 11,910 B가 줄었다. ADR0117의 비교표는 같은 날 시험 삼아 바꿔 본 값이다.

## 실행한 검사

2026-12-27, macOS 개발 PC, 시험용 PostgreSQL 컨테이너(`tests/compose.postgres.yml`). GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all --check`·`cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 688 통과(새 고정 시험 2), DB 시험 311개는 따로 |
| wasm32 `cargo check`·`export-types --check`·`export-admin-types --check` | 통과 |
| 코어 `cargo llvm-cov … --fail-under-lines 95` | 통과, 96.98%(develop 97.01%). `daily.rs` 80/84, 빠진 4줄은 develop과 같은 줄 |
| `migrate` 뒤 `cargo test --locked -p liar-server --test postgres -- --ignored` | 259 통과 |
| 서버 `cargo llvm-cov … -- --include-ignored`·`scripts/check_auth_coverage.py` | 746 통과, 모든 도메인 95% 이상(Event 99.79%·Daily 97.70%), 서버 전체 93.30%, `calendar.rs` 100% |
| `yarn wasm:build`·`fixtures:check`·`tokens:check`·`format:check`·`lint`·`typecheck` | 통과 |
| `yarn test`·`test:worker-probe`·`test:worker-server`·`yarn build` | 게임 웹 592·운영자 웹 143 통과, 빌드 통과 |
| 새 DB로 `yarn test:e2e` | 176 통과(WASM 데일리·연습 포함) |
| `python3 deploy/tests/smoke.py --browser` | PASS. jiff로 바뀐 서버 이미지를 빌드하고 브라우저로 게임·데일리 확인 |
| `cargo audit --deny warnings`·`yarn npm audit --all --recursive` | 통과(예외 위와 같음), "No audit suggestions" |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: 운영자 실DB·E2E·smoke(운영자 crate와 화면 변경 없음, chrono를 쓰지 않음).

## 실행하지 않은 것

- 실제 운영 서버에서의 장기 집계. 날짜 계산 결과가 같다는 것은 고정 시험과 실DB 시험으로만 확인했다.
