# #340 운영 감사·비활성 운영자 패스키의 1년 보존 정리

2026-12-27 운영자·게임 웹 점검의 보완점이다. 요구 ID는 NFR02·NFR07, 시나리오는 [TS55 운영자 보존 정리 확장](../product/19-test-scenarios.md#ts55-운영자-보존-정리-확장--340)이다. 결정은 [ADR0116](../adr/0116-operator-audit-and-passkey-retention.md)에 먼저 적고 [설계23 보존](../design/23-operator-console.md#보존)·[설계12 STRIDE](../design/12-security.md#운영자-서비스-위협-경계-예정)·[운영 절차](../workflow/operator-console.md)를 고쳤다. 1년은 법률 검토 전 제안 값이다(#342).

## 바꾼 것

| 파일 | 변경 |
|---|---|
| `migrations/202612270004_operator_retention.sql` (새 파일) | `ops_admin.purge_expired_audit(batch)`(`SECURITY DEFINER`, `search_path=pg_catalog, pg_temp`, `PUBLIC` 실행 회수)와 `operator_audit_events(occurred_at)` 인덱스 |
| `deploy/admin/admin-grants.sql` | 함수 실행 권한을 `liar_admin_auth`에만 준다 |
| `crates/admin-server/src/ports.rs` | `RetentionStore::purge_expired(batch)`와 `Purged` |
| `crates/admin-server/src/domain/retention.rs` (새 파일) | 한 번에 지우는 최대 행 수 `PURGE_MOST`(1000), 주기 `PURGE_EVERY`(1시간) |
| `crates/admin-server/src/infra/postgres/retention.rs` (새 파일) | 감사는 함수로, 패스키는 1년 넘게 비활성인 운영자의 것만 오래된 순으로 지운다. 운영자 행은 남긴다 |
| `crates/admin-server/src/application/retention.rs` (새 파일) | `keep_retention`: 시작할 때 한 번, 그 뒤 1시간마다. 늦은 주기는 연달아 돌지 않는다 |
| `crates/admin-server/src/main.rs` | 정리 작업을 띄우고 종료할 때 멈춘다 |
| `deploy/tests/admin_smoke.py` | 운영자 역할은 함수를 실행하고 읽기 역할은 못 한다, 로그에 권한 거절(42501)이 없다 |

`crates/admin-server/Cargo.toml`은 시험 전용 tokio에 `test-util` 기능만 더했다(멈춘 시각 시험). 새 crate는 없고 `Cargo.lock`은 그대로다.

## 정한 것

- 기한은 DB 시각(`now()`)으로 판단한다. 함수는 시각을 받지 않으므로 운영자 서비스가 장악돼도 1년이 안 된 감사는 지울 수 없다.
- 감사 표에 대한 `liar_admin_auth`의 권한은 그대로 INSERT·SELECT뿐이다. 직접 DELETE·UPDATE·TRUNCATE는 기존 경계 시험(`database_roles_cannot_cross_the_boundary`)대로 권한 오류다.
- 정리 결과는 감사·`ops_job_runs`에 쓰지 않는다. 실패는 저장소 오류처럼 SQLSTATE만 로그에 남기고 다음 주기에 다시 한다.
- 게임 시험은 한 DB의 여러 schema에 migration을 적용한다. sqlx가 DB 단위 advisory lock으로 migration을 차례로 돌리므로 `CREATE OR REPLACE FUNCTION`이 동시에 겹치지 않는다.

## Red → Green

| 시험 | Red | Green |
|---|---|---|
| `retention.rs` 1년 기준(실PG) | 함수 없음(42883)으로 저장소 실패 | 1년 하루 지난 감사·패스키만 지움, 하루 덜 된 행·활성 운영자 패스키·운영자 행은 남음, 다시 돌리면 0 |
| `retention.rs` 상한(실PG) | 같은 이유로 실패 | 상한 2로 2·2 → 2·1 → 1·0, 오래된 것부터. 0·1001은 `Invalid` |
| `retention.rs` 권한(실PG) | 운영자 역할의 범위 밖 호출이 42883 | 읽기·게임 역할은 42501, 범위 밖·NULL은 22023, 운영자 역할의 함수 바꿔치기는 42501, `prosecdef`와 고정 `search_path` 확인 |
| `application::retention` 주기(단위, 멈춘 시각) | 시작할 때 0번 | 시작 1번, 1시간 전 그대로, 첫 번 실패 뒤에도 2번째, 3시간 뒤 5번, 매번 1000 |

## 실행한 검사

2026-12-27, macOS 개발 PC. GitHub Actions는 꺼져 있어 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)로 대신했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all --check`·`cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 686 통과(새 단위 1), DB 시험 311개는 따로 |
| `migrate` 뒤 `cargo test --locked -p liar-server --test postgres -- --ignored` | 259 통과(새 migration을 여러 schema에 적용) |
| 운영자 `cargo llvm-cov … -- --include-ignored`·`scripts/check_admin_coverage.py` | 113 통과, 규칙 98.66%·서비스 97.99%. 새 파일 두 개 100%, `main.rs`의 새 줄 포함 |
| `yarn build:admin`·`yarn test:e2e:admin` | 통과, 13 통과 |
| `python3 -m unittest discover -s deploy/tests -p "test_*.py"` | 55 통과 |
| `python3 deploy/tests/admin_smoke.py` | PASS. 실제 소유자 역할의 migration·`db-setup` 뒤 운영자 역할의 함수 실행, 읽기 역할 거절, 콘솔 로그에 42501 없음 |
| `python3 scripts/validate_docs.py`·`node scripts/check_mermaid.mjs .` | 통과 |

생략: 게임 웹·운영자 웹 단위 시험과 게임 E2E(웹 코드 변경 없음), 게임 배포 smoke(운영자 smoke가 같은 게임 스택을 띄워 migration을 실제 소유자 역할로 적용), 인증 커버리지(게임 서버 코드 변경 없음), 의존성 감사(lockfile 그대로).

## 실행하지 않은 것

- 실제 운영 DB에서 1년이 지난 뒤의 첫 정리. 1년은 법률 검토 전 제안 값이라 바뀌면 함수·상수·설계 표를 함께 고친다(#342).
