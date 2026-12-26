# #330 명령 receipt와 성공 감사 주간 대조(KR2)

PRD KR2(성공한 명령 receipt 수 대비 succeeded 감사 수, 매주 대조 시 100%)를 콘솔에서 확인할 수 있게 한 기록이다. 계약은 [설계23 주간 감사 대조](../design/23-operator-console.md), 요구 ID는 FR19·KR2, 시나리오는 TS55①, 운영 절차는 [매주 확인](../workflow/operator-console.md#8-매주-확인)이다.

## 바뀐 동작

- 읽기 view `ops_read.command_receipts`(migration `202612270002`): `command_key`·`command_kind`·`result_code`·접수 시각만 있다. 운영자 ID·요청 digest·`result_ref`는 없다. 이용자 정보가 아니라 복구 중에도 보인다. 권한은 기존 `admin-grants.sql`의 `ops_read` 전체 SELECT가 준다(`db-setup` 다시 실행).
- `GET /api/audit/reconciliation`(owner, `read_all_audit`): DB 시각 기준 최근 7일 중 1분이 지나지 않은 것을 뺀 receipt 수, 같은 키의 `succeeded` 감사가 있는 수, 빠진 receipt(오래된 순 최대 50개). 두 연결(게임 읽기·콘솔 감사)이라 키 맞추기는 서비스에서 한다. 조회는 감사에 남기지 않는다.
- 감사 로그 화면의 "감사 대조 · 최근 7일" 카드: 비율(빠짐 없으면 정상 색, 있으면 위험 색), 빠진 명령 표(종류·접수 시각·키 앞 8자리), 목록 밖 수, 다시 시작·개발 이슈 안내, "다시 대조". receipt가 없으면 "대조할 명령 없음"이다.
- 운영 절차 8절: owner가 매주 이 카드를 확인하고, 빠짐이 있으면 콘솔 서버를 다시 시작한 뒤 다시 대조, 그래도 남으면 개발 이슈로 남긴다.
- 운영자 브라우저 시험의 대역 게임 서버도 실제 게임 서버처럼 receipt를 `ops_command_receipts`에 남긴다.

## 코드

| 위치 | 내용 |
|---|---|
| `migrations/202612270002_operator_command_receipt_reads.sql` | receipt 읽기 view |
| `crates/admin-protocol/src/reads.rs` | `AuditReconciliation`·`MissingAudit` |
| `crates/admin-server/src/domain/reconciliation.rs` | 범위 상수, `ReceiptWindow::reconcile`(키당 한 건, 빠짐 50개까지) |
| `crates/admin-server/src/{ports,infra/postgres/reads,infra/postgres/audit}.rs` | `command_receipts(days, settling)`, `succeeded(keys)` |
| `crates/admin-server/src/application/commands.rs`, `http/{commands,mod}.rs` | `CommandService::reconciliation`, 경로 |
| `crates/admin-server/examples/admin_fixture.rs` | 대역 게임 서버의 receipt 저장 |
| `apps/admin-web/src/pages/Audit.tsx`, `services/{api,http-api}.ts`, `locales/{ko,en}.json` | 카드·읽기·문구 |
| 시험 | 도메인 단위 3, 실DB 2(7일·1분 경계, 같은 키 재전송, requested·failed만 있는 receipt, 403·401, 읽기 역할의 열), 읽기 역할 열 이름 검토 목록에 `command_receipts.result_code`, 운영자 웹 단위 3 + HTTP 1, 브라우저 시험 2곳 |

## Red 확인

- 도메인 단위 3개는 `ReceiptWindow`가 없어 컴파일부터 실패했다.
- 실DB 시험 2개(경로·view 없음)와 읽기 역할 열 검토 시험 1개가 구현 전에 실패했다.
- 운영자 웹 단위 시험 2개(대조 카드)가 구현 전에 실패했다.

## 실행한 검사 (로컬, 2026-12-27)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build:admin` | 통과 |
| 운영자 웹 단위 | 138 통과 |
| 운영자 화면과 게임 웹 분리 검사 | 통과 |
| `cargo fmt`·`clippy -D warnings` | 통과 |
| Rust workspace | 676 통과 |
| 운영자 서버(실DB 포함) 커버리지 실행 | 108 통과. 규칙 98.66%·서비스 97.96% |
| 게임 서버 실DB(`--ignored`, migration 연쇄를 여러 schema에 적용) | 259 통과 |
| 새 DB에 migration 두 번 적용·배포 단위 | 통과 |
| 운영자 브라우저 시험(명령 전 "대조할 명령 없음", 명령 뒤 빠짐 없음) | 13 통과 |
| `validate_docs.py` / Mermaid / `git diff --check` | 통과 |
| 운영자 배포 스모크·백업 스모크 | 둘 다 PASS(`db-setup` 뒤 새 view 권한, 복원 뒤 운영자 유지) |

게임 웹과 게임 서버 코드는 바꾸지 않아 게임 브라우저 시험은 돌리지 않았다. 실제 운영에서 매주 확인한 기록은 아직 없다(KR2 측정은 공개 운영 뒤).
