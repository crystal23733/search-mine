# #328 신고 처리 시간 p90(최근 30일)

PRD KR3(신고 접수 후 처리까지 시간, 공개 출시 후 30일간 p90 ≤ 48시간)을 콘솔에서 볼 수 있게 한 기록이다. 계약은 [설계23 신고 큐](../design/23-operator-console.md)의 "처리 시간 p90", 요구 ID는 FR22·KR3, 시나리오는 TS51이다. 새 view·명령·migration은 없다.

## 바뀐 동작

- 신고 큐 요약(`GET /api/reports`, `GET /api/reports/summary`, 대시보드 `reports`)에 `resolved_month`와 `resolution_p90`(초)이 붙는다.
- 대상: 처리 시각이 최근 30일 안인 `actioned`·`dismissed` 신고. 값: "처리 시각 − 접수 시각"의 nearest-rank 90번째 백분위(`percentile_disc(0.9)`). 처리한 신고가 없으면 `null`이다.
- 미처리 신고는 들어가지 않는다. 오래 기다리는 신고는 옆의 "40시간 넘은 미처리"가 보인다.
- 신고 큐 화면 요약 4번째 칸 "처리 시간 p90 · 30일": "N시간 M분", "처리 N건 · 미처리 제외". 48시간을 넘으면 위험 색, 처리가 없으면 "—"와 "30일 안에 처리한 신고 없음".
- 이 값은 지표를 보이는 것이다. KR3 달성은 공개 출시 뒤 실제 신고로 판정하며, 지금 보고하지 않는다.

## 코드

| 위치 | 내용 |
|---|---|
| `crates/admin-protocol/src/reads.rs` | `ReportSummary.resolved_month`·`resolution_p90` |
| `crates/admin-server/src/domain/reports.rs` | `ReportCounts`에 두 값, 요약으로 전달 |
| `crates/admin-server/src/infra/postgres/reads.rs` | `report_counts`에 30일 처리 수와 `percentile_disc(0.9)` |
| `apps/admin-web/src/pages/Reports.tsx`, `locales/{ko,en}.json` | 요약 칸과 문구 |
| 시험 | 실DB p90 시험(30일 경계·미처리 제외·nearest rank·없음 null), 기존 신고 시험의 처리 시각을 접수 시각 기준으로 고정, 운영자 웹 단위 1, 브라우저 시험 처리 전후 |

## Red 확인

- 실DB 신고 시험 2개가 구현 전에 실패했다(요약에 두 값이 없음). 도메인 단위 시험은 필드가 없어 컴파일부터 실패했다.
- 운영자 웹 단위 시험 1개가 구현 전에 실패했다.

## 시험 정확도

기존 신고 시험은 처리 시각을 `now()-10시간`처럼 다른 문장의 `now()`로 넣고 있었다. 접수와 처리 문장 사이의 몇 밀리초 때문에 처리 시간이 1초 달라질 수 있어 `created_at + 40시간`처럼 접수 시각 기준으로 바꿨다. 뜻(10시간 전, 2시간 전에 처리)은 같다.

## 실행한 검사 (로컬, 2026-12-27)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build:admin` | 통과 |
| 운영자 웹 단위 | 135 통과 |
| 운영자 화면과 게임 웹 분리 검사 | 통과 |
| `cargo fmt`·`clippy -D warnings` | 통과 |
| Rust workspace | 673 통과 |
| 운영자 서버(실DB 포함) 커버리지 실행 | 103 통과. 규칙 98.64%·서비스 97.93% |
| 게임 서버 실DB(`--ignored`) | 259 통과 |
| 새 DB에 migration 두 번 적용·배포 단위 | 통과 |
| 운영자 브라우저 시험(처리 전 "—", 세 건 처리 뒤 "4N시간 M분 · 처리 3건") | 13 통과 |
| `validate_docs.py` / Mermaid / `git diff --check` | 통과 |

게임 웹과 게임 서버 코드는 바꾸지 않아 게임 브라우저 시험은 돌리지 않았다. 실제 신고량이 없으므로 KR3 달성 여부는 측정하지 않았다.
