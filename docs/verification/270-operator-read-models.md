# #270 운영 조회 view·전용 DB 역할·API

[설계23 운영 조회](../design/23-operator-console.md#운영-조회-fr20)와 [조회 view와 DB 역할](../design/23-operator-console.md#조회-view와-db-역할)의 P2-1 부분이다. 화면은 #273에서 만든다. **실시간 현황(#272)과 작업 결과(#271)는 이 이슈에 없다.**

## 만든 것

| 위치 | 역할 |
|---|---|
| `migrations/202612220001_operator_read_models.sql` | `ops_read` schema의 view 8개와 닉네임 검색 인덱스. 배포 schema에서만 만든다 |
| `deploy/admin/admin-grants.sql`, `setup-db.sh` | `liar_admin_read` 역할(읽기 전용 기본값·연결 6·3초 제한)과 view SELECT 권한만 부여 |
| `crates/ops-protocol` | `read_operations`, `read_players` 권한(둘 다 viewer부터) |
| `crates/admin-protocol/src/reads.rs` | 조회 응답 DTO. TS 타입은 `packages/admin-protocol`에 생성 |
| `crates/admin-server` | `ReadModel` port와 PostgreSQL 구현(별도 읽기 전용 pool), `LookupService`, 조회 경로 6개, 423 `quarantined` |
| `apps/admin-web` | 새 오류·감사 동작·대상의 ko/en 문구와 오류 코드 인식(화면은 #273) |

## 시나리오와 시험

`crates/admin-server/tests/lookup.rs`가 실제 PostgreSQL에서 migration 전체를 적용하고 HTTP로 확인한다(TS48).

| 시험 | 확인 내용 |
|---|---|
| `accounts_are_found_by_identifier_or_nickname_prefix_twenty_at_a_time` | ID·매치 ID·닉네임 접두(대소문자 무시) 검색, 같은 이름 둘을 포함한 47명을 20·20·7로 나눠 빠짐·중복 없이 받음, 응답은 ID·닉네임·가입일·마지막 접속일만, `%`는 문자로 취급, 1자·빈 값·NUL·잘못된 cursor·모르는 인자 거절 |
| `an_account_shows_ninety_days_of_results_and_the_visit_is_recorded` | 보존 기한이 지난 매치·데일리 기록 제외(기한 1초 뒤), 열람마다 `account.viewed` 감사 |
| `a_match_shows_every_seat_but_never_the_board` | 4인 매치의 좌석 순서·현재 닉네임, 삭제 계정 좌석은 `deleted`이고 결과 없음, 응답 필드 목록 고정, 응답·감사에 seed·replay·digest 표식 0건, `match.viewed` 감사 |
| `dailies_list_verified_times_in_the_public_order` | 공개 순위와 같은 순서(같은 시간이면 실수가 적은 쪽 먼저), 닉네임·검증 시간 없는 기록 제외, 기록 없는 날은 0 |
| `the_dashboard_keeps_missing_incomplete_and_zero_apart` | 집계 없음(null)·미완결·0을 구분 |
| `a_recovery_closes_player_data_but_not_the_dashboard` | 복구 상태 없음·quarantined·sealed·다른 DB에서 복사된 상태 모두 423, view도 0행. 이탈로 끝난 판은 완료로 셈 |
| `nothing_is_shown_when_the_visit_cannot_be_recorded` | 감사 기록이 실패하면 상세를 보여 주지 않음 |
| `the_read_role_reaches_views_only_and_changes_nothing` | `liar_admin_read`로 원본 표·`ops_admin` SELECT 거절, view 쓰기 거절 |

그 밖에 `tests/access.rs`의 역할 표에 새 경로 6개, `tests/process.rs`가 실제 실행 파일을 두 DB URL로 시작, 규칙 단위 시험(검색어·cursor·빈 좌석), `ops-protocol` 역할 표, `admin-web`의 423 인식 시험을 추가했다.

## Red 확인

- 조회 경로를 router에서 뺀 상태로 `lookup.rs`를 실행해 7개 실패(역할 시험 1개만 통과)를 확인한 뒤 경로를 넣었다.
- 빈 좌석 채우기를 끈 상태에서 `deleted_accounts_keep_their_seats_in_order` 실패를 확인했다.
- 처음 view는 완료 매치를 clear·timeout·forfeit만으로 세었다. 이탈로 끝난 판을 넣은 시험이 1 대 2로 실패하는 것을 확인하고 게임의 `PublicEndReason::completed` 기준으로 고쳤다.
- 화면의 오류 코드 목록에서 `quarantined`를 뺀 상태로 새 시험이 실패하는 것을 확인했다.
- 필드 설명 주석 때문에 생성 TS 파일 줄 끝에 공백이 남았다. 이를 잡는 프로토콜 시험의 실패를 확인한 뒤 생성 함수에서 지웠다.

## 실행한 검사 (로컬, 2026-12-22)

GitHub Actions가 꺼져 있어([작업 규칙](../workflow/git-workflow.md#github-actions-사용-중지)) 모두 로컬 PostgreSQL 18 컨테이너에서 실행했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 557개 통과 |
| `cargo test -p liar-admin-server --test lookup -- --ignored` | 8/8 통과 |
| `migrate` 후 `cargo test -p liar-server --test postgres -- --ignored` | 236개 통과. 새 migration이 게임 시험의 임시 schema 방식과 충돌하지 않음 |
| 운영자 커버리지(`cargo llvm-cov` + `scripts/check_admin_coverage.py`) | 규칙 99.03%, 서비스 98.26%. 새 파일 4개 100% |
| `yarn types:check` | 통과 |
| `yarn format:check`, `yarn lint`, `yarn typecheck`, `yarn test` | 통과(485개 + 55개) |
| `yarn build`, `yarn build:admin`, `node scripts/check-operator-separation.mjs --require-builds` | 통과 |
| `yarn test:e2e:admin` | 9/9 통과 |
| `python3 deploy/tests/admin_smoke.py` | 통과. 읽기 계정이 view만 읽고 원본 표·`ops_admin`·쓰기를 거절, 연결 상한 6과 읽기 전용 기본값 확인 |
| `deploy/tests/backup_smoke.py`, `ledger_smoke.py`, 배포 단위 시험 46개 | 통과 |
| 문서 검사·Mermaid | 통과 |

게임 화면과 게임 배포는 바꾸지 않아 `yarn test:e2e`와 `deploy/tests/smoke.py --browser`는 실행하지 않았다.

## 남은 것

- 실제 운영 DB에 적용한 뒤 `db-setup`을 다시 실행해야 조회가 열린다. [운영자 콘솔 절차](../workflow/operator-console.md#5-업데이트와-되돌리기)에 적었다.
- 검색 성능은 5만 계정 임시 DB에서 접두 검색이 인덱스를 써 0.45ms였다. 실제 장비 측정은 P6에서 한다.
- 제재 요약·신고 등 다른 view는 각 단계(P3~P5)에서 추가한다.
