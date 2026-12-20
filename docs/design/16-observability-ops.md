# 16. 관측·배포·복구 운영

> 대응: FR16, NFR07 · 배포·백업/권리 원장·통제된 재개 도구는 구현됨. 실제 호스트·별도 매체·이전 release·RPO/RTO는 #24/#25/#26에서 검수한다. [현행 변경표](19-design-evolution.md). 아래 이슈별 문단의 후속 표기는 당시 기록이다.

```mermaid
flowchart LR
  Build[승인 PR merge와 image digest] --> Backup[DB backup과 restore 확인]
  Backup --> Drain[새 매칭 중지와 현재 판 drain]
  Drain --> Deploy[호환 migration과 새 container]
  Deploy --> Health[ready와 대표 대전 확인]
  Health -->|성공| Resume[매칭 재개]
  Health -->|실패| Rollback[이전 image와 호환 schema 복귀]
```

## 로그와 헬스

구조화 JSON: timestamp, level, request_id, component, match_id, action_type, outcome_code, duration_ms. 토큰·쿠키·집IP·nickname·secret seed·정답은 redact. stdout rotation7일 제안. 진단에 필요한 account ID는 접근 제한 로그에서만 가명화하고 제품 이벤트와 분리한다.

live는 process alive, ready는 DB·schema version·입장 capacity·worker health. 공개에는 boolean/안정 code만, 내부에는 bounded queue length·active matches·solver timeout·input p95·WS disconnect·DB write 실패·disk 여유·backup age를 제공한다. Uptime Kuma는 선택이며 무료 한도나 외부 모니터링 계정을 전제로 하지 않는다.

## 운영자 웹/API (목표)

[설계22](22-operator-service.md)의 독립 운영자 서버로 기존 익명 집계·health·백업 결과와 향후 내부 상태 관측을 사설 운영 UI에서 제공한다. 승인된 운영자만 별도 인증 후 최소 범위로 조회하고, 계산시각·missing/stale·격리 상태를 표시한다. 운영 화면의 조회 실패·독립 재시작이 진행 중인 게임에 영향을 주지 않도록 자원과 권한을 분리한다. 계정 제재 등 변경 작업은 [설계23](23-operator-console.md)·[ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)의 게임 서버 ops listener 명령·감사·되돌릴 수 있는 점검(AdmissionGate Paused)으로 구체화했다. 점검 Paused와 기존 SIGTERM drain은 같은 lock·취소 경로를 공유하며, 재시작이 필요한 배포는 기존 호스트 절차를 쓴다. 현재 CLI와 호스트 운영 도구는 기존 절차로 이용한다.

## 업데이트·롤백

1. 리뷰된 develop commit의 image digest·static manifest·rules version을 기록한다.
2. 백업·disk·schema 호환성 확인. 새 매칭 차단/readiness503, 기존 판의 입력·재접속과 저장을 최대300초 drain한다. 이후 HTTP는 최대5초, 성공 후 CPU worker 정리는 최대2초다. 저장 실패·owner 상실·시간 초과는 오류 종료한다.
3. expand migration 후 서버와 정적 자산 배포, health·account·bot/human test·daily 검증.
4. 실패하면 이전 image/static manifest로 돌아가고 contract migration을 배포와 동시에 하지 않는다.
5. 결과·측정·복구 시간은 운영 이슈에 기록한다. 무중단 다중 서버 운영은 주장하지 않는다.

## 장애

정전·회선: 캐시된 local mode 안내, 온라인 판은 복구 시 abort. DB 장애: 새 공식 대전·순위 쓰기 차단, bounded pending 결과 재시도, 데이터 손실 여부 확인. disk full: admission 중지·백업 공간 정리 정책·임의 삭제 금지. Tunnel 장애: 사용자 계정/토큰/connector 로그 확인, origin 포트 공개로 우회하지 않는다.

### 백업 복원과 통제된 재개

복구 훈련은 별도 빈 DB에서 암호화 archive 인증/checksum→pg_restore→migration/schema 확인→quarantine→최신 권리 원장 재적용·보존 정리→명시 재개→대표 인증/순위/readiness→실측 RPO/RTO 기록 순서다. dump 복원 성공이나 checkpoint `matched`만으로 서비스 접근을 열지 않는다. 계정 삭제가 백업에 최대28일 남는 사실은 정책에 고지하고, 삭제된 계정·연결·세션을 복원 서비스에서 되살리지 않는다.

```mermaid
flowchart TD
  Restore[별도 DB에 인증한 백업 복원] --> Quarantine[서비스 차단 quarantine]
  Quarantine --> Compare[전체 인증 checkpoint와 현재 원본 권리 비교]
  Compare --> Seal[원본 owner 확보와 writer sealed]
  Seal --> Apply[삭제 연결해제와 세션 정리]
  Apply --> Retain[원래 보존기간 정리와 incident 재확인]
  Retain --> Activate[대상 명시 active 전환]
  Activate --> Verify[일반 시작의 journal abort와 ready 확인]
  Compare -->|원본 또는 최신 근거 없음| Hold[격리 유지]
  Retain -->|실패 시간초과 잠긴 행| Hold
```

원본 writer를 차단한 뒤 대상만 재개하는 [ADR0106](../adr/0106-controlled-recovery-resume.md)을 따른다. 원본 sealed/대상 quarantine 중간 장애는 안전한 재시도 상태다. 원본이나 최신 권리의 완전성을 확인할 자료가 없으면 자동 재개하지 않는다. gate 없는 과거 이미지나 직접 SQL로 우회하지 않는다. 목표 RPO24h/RTO2h·실제 별도 매체·이전 이미지 호환은 훈련 전 달성으로 표시하지 않는다.

실행 명령·키/매체·주기/receipt는 [암호화 백업](../workflow/encrypted-backups.md), [복구 격리](../workflow/recovery-quarantine.md), [암호화 권리 원장](../workflow/encrypted-rights-ledger.md), [release 운영](../workflow/release-operations.md)을 따른다. 이 운영자용 archive는 사용자 데이터 파일 다운로드 기능과 별도다.

## 운영자 확인 항목

미니 PC 사양·OS, 전력 실측, 디스크/별도 백업 매체, 자동재시작, 유선 회선/통신사 가정용 서비스 제공 약관, 도메인/Cloudflare 계정, AdSense 사이트/자동광고 승인, Google 인증 CMP, 운영자 연락처, 번역 검수·미성년자 방침을 확인한다. 비밀값을 이슈나 채팅에 붙여넣지 않는다.

운영 runbook의 독립 구현은 #211에서 고유 로컬 Docker Compose·nginx·DB·stop으로 검증한다. 실제 Tunnel/계정 연결·미니 PC/회선·운영 배포는 사용자 입력과 별도 검수 뒤에만 진행하며 유료 서비스를 생성하지 않는다.


#103 [ADR0047](../adr/0047-durable-lobby-admission.md): 공개 runtime은 typed journal owner를 claim하고 startup unknown abort 완료 뒤 serving한다. owner failure는 기존 serve guard로 종료하며 단일 인스턴스 교체를 유지한다. 재시작은 원래 admitted retention 기준을 유지하고 seed/통계를 복구 추측하지 않는다. 물리 삭제/백업25와 하드웨어26·새로고침 결과 발견은 별도다.


#134 FR16·NFR01/02/05/07/08·TS20/21/22/24/29/31/34/35/36 → [ADR0063](../adr/0063-event-domain-contracts.md) → closed client/server 권위·목적별 consent/identity·30일/달력13개월·bounded NSM/D7/완결성·domain95 누락 방지 → [검증134](../verification/134-event-domain-contracts.md). 실제 PG 수집/retention·권리/운영·상위20은 후속이다.

#140 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/35 → [ADR0066](../adr/0066-bounded-raw-event-retention.md) → 원래 occurred_at30일 물리 삭제·500개/transaction·2초/SKIP LOCKED·최소 row-lock 권한·main 별도 maintenance → [검증140](../verification/140-bounded-raw-event-retention.md). calendar13개월/first-normal/NSM·D7와상위20은후속이다.

#140 내부 event_retention 로그는 complete의 deleted/has_more/batches 또는 invalid_clock/unavailable code만 포함한다. 정상 주기60초·cycle최대8batch/2초·진전0 중단이고 backlog/장애/비활성·중단 시간에는 물리 지연이 생긴다. 조회 논리 만료는 즉시 적용되며 시작 시 첫 tick으로 정리를 재개한다. 실제 운영 backlog 처리량/최대 지연은26에서 측정한다. DDL 운영자는 실제 serving 역할에 product_events UPDATE(id)만 추가하며 secret/집IP/DB포트를 공개하지 않는다.


#143 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0067](../adr/0067-authoritative-metric-snapshots.md) → collection/30일 경계·RR/2초/10000입력·권위 first-normal 근거·NSM/D7 불완전 거절 → [검증143](../verification/143-authoritative-metric-snapshots.md). 새 개인 first marker/평생flag 없이 기존 source90일을 사용하며 익명 저장/13개월/운영조회·상위20 감사는 후속이다.


#145 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0068](../adr/0068-anonymous-metrics-retention-and-operations.md) → same-RR 익명 scalar 집계·원래13달력개월/500개2초 정리·자동주기/로컬운영·계정삭제·상위20 감사 → [검증145](../verification/145-anonymous-metrics-retention-and-operations.md). optional21/외부42·25/26·27·미확정83/141은 별도다.

운영 metrics CLI는 private DB 환경에서 `cargo run --locked -p liar-server --bin metrics -- read weekly_nsm 2026-10-12` 또는 `refresh d7 2026-10-05` 형식으로 실행한다. 날짜는 형식 예시이며 실제 collection/30일 완결성을 만족하는 기간만 refresh한다. 현재NSM은정상60초, 이전주/각matureD7는정상약23분순환이고 실제 computed_at/observed_through와30분stale를표시한다. 없는기간은missing,13개월밖은expired,표본0/미성숙D7rate는null이다. past final에도계산시각/stale를숨기지않는다. 공개HTTP admin/외부SaaS/자동메시지없음. 장애·backlog 때갱신/물리삭제가늦어질수있으며미니PC실제성능은26에서측정한다.


#148 NFR01/02/05/07/08 · TS15/16/20/21/31 → [ADR0069](../adr/0069-main-preparation-diagnostics.md) → 실제 child별 고유 로그·단조 단계/실패 상태·재시작 보존 → [검증148](../verification/148-main-preparation-diagnostics.md). 상위141의 미확정 준비 원인과 진단 보존을 구분한다.


#206 FR16·NFR01/02/05/07/08·TS20/21/28/31/35/36 → [ADR0095](../adr/0095-normal-shutdown-signals.md) → UnixSIGTERM/SIGINT 정상종료·private factory/child검증·fatal불변 → [검증206](../verification/206-normal-shutdown-signals.md). 활성게임drain/실제Docker·호스트24/83은별도다.


#208 FR03/06/07/14/16·NFR01/02/05/07/08·TS15/16/20/21/28/31/35/36 → [ADR0096](../adr/0096-online-shutdown-drain.md) → 정상신호 후 새매칭 차단·기존 판/재접속/저장 drain·ready503·bounded 실패종료 → [검증208](../verification/208-online-shutdown-drain.md). 실제Docker/호스트24·백업25/성능26/83은별도다.


#211 FR01/10/11/14/16·NFR01/02/05/07/08·TS15/16/18/19/20/21/26/28/31/35/36 → [ADR0097](../adr/0097-isolated-container-deployment.md) → locked source 이미지·파일secret/nonroot·공개포트0·nginx32locale/오류·API/WS·정상stop → [검증211](../verification/211-isolated-container-deployment.md). 실제계정/호스트24·백업25/성능26/83은별도다.

#215의 source_retention은 원래7일 seed/replay와90일 online/daily 원본을 정리한다. 5단계 각100/합계500개 이하, 기존2초/최대8batch/60초 주기와 maintenance pool2를 공유한다. deleted는 삭제 행과 비밀 필드를 비운 원본 행 수의 합이며 ID/내용은 로그에 남기지 않는다. fresh raw cascade 시 coverage를 같은 transaction에서 전진시키고 invalid_clock/unavailable이면 rollback한다. 조회 만료는 기존대로 즉시 적용하며 실제 backlog/최대 물리 지연은 #26 검수 대상이다. [ADR0099](../adr/0099-source-retention.md)·[검증215](../verification/215-source-retention.md)를 따른다.
