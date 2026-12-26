# #325 대시보드 운영 상태 요약과 신고 메뉴 배지

점검이 진행 중인지, 꺼진 기능 스위치가 있는지, 처리할 신고가 쌓였는지를 대시보드 한 화면과 메뉴에서 보이게 한 기록이다. 계약은 [설계23 대시보드 운영 상태와 신고 배지](../design/23-operator-console.md), 요구 ID는 FR20·FR22·FR23, 시나리오는 TS48⑥·TS51(배지)이다. 새 view·명령·migration은 없다.

## 바뀐 동작

- `GET /api/dashboard`에 `service`(진행 중 점검 창 중 가장 늦게 끝나는 것, 다음 점검 창, 표시 중·예정 공지 수, 꺼진 스위치)와 `reports`(신고 큐 요약)가 붙는다. `service`는 공지·점검 화면과 같은 행에서 계산하므로 두 화면이 어긋나지 않는다. 복구 중에는 `service`만 있고 `reports`는 `null`이다.
- `GET /api/reports/summary`: 신고 큐 요약만 돌려준다. 권한 `read_players`, 복구 중 423 `quarantined`, 감사 없음.
- 대시보드 "운영 상태" 카드: 점검·공지·기능 스위치·미처리 신고 4칸. 진행 중 점검과 꺼진 스위치는 경고 색, 40시간 넘은 미처리 신고는 위험 색이다. 칸을 누르면 해당 화면으로 간다.
- 메뉴 "신고 큐" 옆 배지: 처음과 60초마다 백그라운드로 읽어 유휴 시간을 늘리지 않는다. 0·읽기 실패·복구 중이면 숨기고, 화면 낭독기는 "미처리 신고 N건(, 40시간 넘은 신고 M건)"으로 읽는다.

## 코드

| 위치 | 내용 |
|---|---|
| `crates/admin-protocol/src/reads.rs` | `ServiceSummary`·`WindowSpan`, `DashboardView.service`·`reports` |
| `crates/admin-server/src/domain/service.rs` | `ServiceRows::summary` |
| `crates/admin-server/src/application/lookup.rs`, `http/{lookup,mod}.rs` | 대시보드에 요약 결합, `report_summary`와 경로 |
| `apps/admin-web/src/pages/Dashboard.tsx`, `ui/organisms/Sidebar.tsx`, `routes.ts`, `styles.css` | 운영 상태 카드, 메뉴 배지 |
| `apps/admin-web/src/services/{api,http-api}.ts`, `locales/{ko,en}.json` | 요약 읽기, 문구 |
| 시험 | 도메인 단위 2, 실DB(조회·신고·서비스 화면) 단언 보강, 운영자 웹 단위 4 + HTTP 1, 운영자 브라우저 시험 단언 보강 |

## Red 확인

- 도메인 요약 단위 시험 2개는 `ServiceRows::summary`가 없어 컴파일부터 실패했다.
- 운영자 웹 단위 시험 4개(운영 상태 카드 2, 배지 2)가 구현 전에 실패했다.
- 브라우저 시험의 첫 실행에서 배지의 낭독 이름이 "신고 큐 , 미처리…"로 나왔다. Chromium이 메뉴 글자와 배지 사이에 공백을 스스로 넣기 때문이다. 쉼표를 빼고 공백 하나로 바꿔 jsdom과 Chromium이 같은 뜻으로 읽게 했다.

## 실행한 검사 (로컬, 2026-12-27)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| 웹 `format:check`·`lint`·`typecheck`·`types:check`·`build:admin` | 통과 |
| 운영자 웹 단위 | 134 통과 |
| 운영자 화면과 게임 웹 분리 검사 | 통과 |
| `cargo fmt`·`clippy -D warnings` | 통과 |
| Rust workspace | 673 통과 |
| 운영자 서버(실DB 포함) 커버리지 실행 | 102 통과. 규칙 98.64%·서비스 97.92% |
| 게임 서버 실DB(`--ignored`) | 259 통과 |
| 새 DB에 migration 두 번 적용 | 통과 |
| 배포 단위 | 통과 |
| 운영자 브라우저 시험(대시보드 운영 상태, 모더레이터·owner 메뉴 배지, 360px 넘침 없음 포함) | 13 통과 |
| `validate_docs.py` / Mermaid / `git diff --check` | 통과 |

게임 웹과 게임 서버 코드는 바꾸지 않아 게임 브라우저 시험은 돌리지 않았다. 화면 낭독기 실제 청취는 하지 않았다.
