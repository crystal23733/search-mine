# #271 작업 결과 기록과 조회

[설계23 작업 결과 기록](../design/23-operator-console.md#작업-결과-기록-271)의 P2-2 부분이다. 화면은 #273에서 만든다.

## 만든 것

| 위치 | 역할 |
|---|---|
| `migrations/202612220002_operator_job_runs.sql` | `ops_job_runs` 표(작업·단계·성공/실패·결과 코드·시각, CHECK로 짧은 코드만)와 `ops_read.job_runs` view(90일) |
| `deploy/serving-grants.sql` | `liar_app`에 INSERT·DELETE와 `id`·`finished_at` 열 SELECT만. UPDATE·다른 열 SELECT·TRUNCATE 없음 |
| `crates/server/src/operations` | 기록 규칙(`RecordingPolicy`), `JobReporter`, PostgreSQL 기록(90일 지난 행 100개까지 함께 삭제) |
| `crates/server/src/events/{maintenance,aggregate_maintenance}.rs`, `main.rs` | 보존 정리 4종과 지표 집계가 주기마다 결과를 알림 |
| `deploy/record-job.sh`, `backup.compose.yml`의 `job-record` | 호스트 작업 한 단계의 결과를 psql 변수로 기록 |
| `deploy/maintenance.py` | 백업·원장의 각 단계가 끝나면 기록. 실패해도 영수증의 결과·종료 코드는 그대로이고 `recorded`에만 표시 |
| `crates/admin-protocol`, `crates/admin-server` | `GET /api/jobs`(`read_operations`): 작업 4개마다 마지막 성공·마지막 실패·최근 20개 |

## 시나리오와 시험

| 시험 | 확인 내용 |
|---|---|
| `tests/unit/job_runs.rs` | 첫 결과·결과가 바뀔 때·같은 결과면 1시간마다 기록, 시계가 거꾸로 가도 기록, 기록 실패는 다음 주기에 다시 시도, 끝 시각이 시작보다 앞서지 않음 |
| `tests/unit/event_maintenance.rs` | 실제 1분 주기에서 실패→성공→성공 세 번 중 두 번만 기록 |
| `tests/unit/aggregate_maintenance.rs` | 새 기간의 "자료 부족"은 정상, 다른 오류는 실패 |
| `tests/postgres/job_runs.rs` | 실제 DB에 기록, 91일 지난 행은 다음 기록 때 삭제·89일은 유지, 대문자·경로·하루 넘는 기간은 DB가 거절 |
| `admin-server/tests/jobs.rs` | 실제 `serving-grants.sql`의 `liar_app`으로 기록. 한 번도 안 돌아간 작업은 `null`(실패와 구분), 최근 20개보다 오래된 실패도 표시, 90일 지난 행은 숨김, 복구 확인 중에도 열림, 감사 기록 없음, `liar_app`의 UPDATE·SELECT·TRUNCATE 거절, 읽기 역할은 view만 |
| `deploy/tests/test_maintenance.py` | 단계마다 기록 요청, 기록 실패가 결과를 바꾸지 않음, 값은 셸을 거치지 않는 인자 |
| `deploy/tests/backup_smoke.py` | 실제 PostgreSQL 18과 `job-record` 단계로 기록, SQL처럼 생긴 단계 이름·경로 결과 코드 거절, 게임 역할의 UPDATE·SELECT·TRUNCATE 거절, `job-record`가 가진 비밀은 `db_serving_password` 하나 |

## Red 확인

- 기록 규칙을 항상 "기록"으로 바꾸고 실패한 기록도 성공으로 친 상태에서 단위 시험 2개 실패.
- 보존 정리의 기록 호출을 빼고, 집계의 "자료 부족" 분류를 지운 상태에서 각 시험 실패.
- 기록 문장에서 만료 삭제를 끈 상태에서 DB 시험 실패(3 대 2).
- `serving-grants.sql`의 새 권한 줄을 뺀 상태에서 운영자 통합 시험 2개가 `permission denied`로 실패.
- 작업 요약에서 정렬을 뺀 상태에서 규칙 시험 실패.
- 정기 작업 스크립트를 고치기 전에 새 배포 단위 시험 2개 실패.
- #270의 view 열 이름 검사가 새 `job_runs.result_code`를 잡았다. 고정된 짧은 결과 단어라 검토한 목록에 이유와 함께 넣었다.

## 실행한 검사 (로컬, 2026-12-22)

GitHub Actions가 꺼져 있어 모두 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 562개 통과 |
| `migrate` 후 `cargo test -p liar-server --test postgres -- --ignored` | 237개 통과(새 `job_runs` 포함) |
| `cargo test -p liar-admin-server -- --include-ignored` | 55개 통과 |
| 게임 서버 커버리지(`scripts/check_auth_coverage.py`) | 새 작업 기록 규칙 98.39%, 서버 전체 92.76%, 다른 도메인 모두 95% 이상 |
| 운영자 커버리지(`scripts/check_admin_coverage.py`) | 규칙 99.07%, 서비스 98.29% |
| `yarn types:check`, `format:check`, `lint`, `typecheck`, `test` | 통과(485개 + 55개) |
| `yarn build`, `build:admin`, 운영자 분리 검사, `yarn test:e2e:admin` | 통과(브라우저 9/9) |
| `deploy/tests/backup_smoke.py` | 통과(작업 기록 2건, 거절·권한 확인 포함) |
| `deploy/tests/smoke.py --browser` | 통과. 새 권한과 기록을 쓰는 게임 서버 이미지가 실제 컨테이너에서 정상 시작·종료 |
| 배포 단위 시험 | 47개 통과 |
| 문서 검사·Mermaid | 통과 |

운영자 배포 설정은 바꾸지 않아 `admin_smoke.py`는 #270에서 실행한 결과를 그대로 둔다. 게임 화면은 바꾸지 않아 `yarn test:e2e`는 실행하지 않았다.

## 남은 것

- 실제 호스트의 systemd timer로 실행한 기록은 확인하지 않았다(P6).
- 영수증 파일(`/var/lib/liar-maintenance`)과 DB 기록은 별개다. 상태 검사(`maintenance.py status`)는 전과 같이 영수증만 본다.
