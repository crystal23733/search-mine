# #307 신고 처리·방 닫기·이름 초기화 명령

[설계23 신고 처리와 방 조치 명령 계약](../design/23-operator-console.md#신고-fr22)과 FR22·FR24의 서버 단계 기록이다. 운영자(moderator)가 접수된 신고를 기각하거나 조치로 닫고, 공개 방을 닫거나 방 이름을 방장 닉네임으로 되돌린다. 매치 무효는 #311, 콘솔 신고 큐와 방 화면은 #308, 게임 웹 8언어 안내는 #309다.

## 만든 것

| 위치                                                                                       | 역할                                                                                                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/src/commands.rs`                                                      | `report_resolve`(기각 사유 2개 또는 조치 사유와 제재 ID)·`room_close`·`room_reset_name` 명령. 모두 moderator, 제재 묶음(`enabled`에서만). nil ID·모르는 필드·기각에 붙은 제재 거절                                                                                                                                                    |
| `crates/server/src/operations/commands.rs`                                                 | `resolve_result`: 없음 404 / 열린 신고는 적용(제재가 없거나 남의 것이면 conflict) / 처리된 신고는 같은 결론이면 unchanged, 다르면 conflict. 방 명령은 `RoomOperations`가 있을 때만(없으면 503) `apply_in_memory`로                                                                                                                    |
| `crates/server/src/operations/command_store.rs`                                            | 신고·연결 제재 행을 잠그고 판정 뒤 처리 열을 씀. 메모리 명령은 키 단위 advisory lock → receipt 조회 → 효과 → 기록. 기록 실패 시 효과는 남고 503. 같은 키를 동시에 보내도 효과는 한 번                                                                                                                                                 |
| `crates/server/src/rooms/mod.rs`, `projection.rs`                                          | 대기·준비 중인 방은 바로 닫힘(준비는 취소). 카운트다운·진행 중이면 `closing`: 목록·초대 코드·참가에서 빠지고 준비·설정·내보내기·시작은 `room_closed_by_operator`, 나가기는 됨. 결과 60초 뒤 또는 카운트다운 취소 시 닫힘. 닫힌 방 멤버에게 10분 동안 한 번 안내. 이름 초기화는 방장 닉네임, 대기·결과·준비 중이면 준비 해제·준비 취소 |
| `crates/server/src/lobby/{rooms,rooms_http,service}.rs`, `operations/live.rs`, `main.rs`   | 로비 잠금·시계 아래 방 조치, 사라진 준비 작업·결과 정리, 상태 조회의 닫힘 안내(409), 종료 중인 로비는 503. 서버 조립에서 명령 서비스에 방 조치를 붙임                                                                                                                                                                                 |
| `crates/protocol/src/rooms.rs`, `apps/web/src/services/rooms/decode.ts`                    | `RoomView.closing`(참일 때만)과 `room_closed_by_operator` 오류. 게임 웹은 받아들이기만 하고 안내 문구는 #309                                                                                                                                                                                                                          |
| `migrations/202612240004_report_resolution.sql`, `deploy/serving-grants.sql`               | `resolution_reason`과 상태별 사유 CHECK(열린 신고는 없음, 처리된 신고는 결론에 맞는 사유만, NULL도 거절). `liar_app`의 처리 열 UPDATE에 추가                                                                                                                                                                                          |
| `crates/admin-protocol/src/lib.rs`, `crates/admin-server/src/domain/{audit,commands}.rs`   | 감사 `report.resolve`·`room.close`·`room.reset_name`, 대상 `report`·`room`. 신고 처리 감사는 결론과 연결 제재 ID만, 방 명령은 사유만                                                                                                                                                                                                  |
| `apps/admin-web/src/locales/{en,ko}.json`, `crates/admin-server/examples/admin_fixture.rs` | 감사 종류 문구, 시험 fixture의 새 명령(방은 없음 응답)                                                                                                                                                                                                                                                                                |

## 시나리오와 시험

| 시험                                                                 | 확인 내용                                                                                                                                                                                                                                                                                                                                           |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/ops-protocol/tests/report_room_commands.rs`                  | 직렬화 왕복, 역할·묶음·대상, kind 문자열, 기각에 제재 ID·잘못된 사유·메모 필드·`escalated`·사유 누락 거절, nil ID 거절                                                                                                                                                                                                                              |
| `crates/server/tests/report_room_commands.rs`                        | 판정 표 전부, 방 명령은 메모리에만 작용하고 계정 제외를 부르지 않음, 같은 키 재전송은 효과 없이 재생, 방 조치가 없거나 로비가 못 받으면 503, `operations` 접근에서는 꺼짐, viewer 거절                                                                                                                                                              |
| `crates/server/tests/rooms_operator.rs`                              | 대기 방 즉시 닫힘·안내 한 번·10분 뒤 없음·새로 만들거나 참가하면 지워짐, 준비 중 방 닫으면 준비 무효, 진행 중 방의 closing 보기·목록/참가 없음·종료 뒤 준비/내보내기/설정/시작 거절·나가기 허용(나간 사람은 안내 없음)·결과 60초 뒤 닫힘, 카운트다운 취소 시 즉시 닫힘, 이름 초기화의 준비 해제·준비 취소·카운트다운/진행 중 유지, `closing` 직렬화 |
| `crates/server/tests/lobby_service.rs`                               | 로비를 거친 이름 초기화(적용→변화 없음)와 닫기(적용→없음), 두 멤버 모두 상태 조회에서 한 번 409 뒤 방 없음, 목록에서 빠짐, 멤버가 다시 방을 만듦, 종료 중 로비는 503                                                                                                                                                                                |
| `crates/server/tests/postgres/report_commands.rs` (실DB, `liar_app`) | 신고 처리: 없음, 남의 제재·없는 제재 conflict, 적용 열 값, 재시도 재생, unchanged·conflict, 기각, 제재 삭제 시 연결 null. 메모리 명령 receipt: 재생·키 재사용 거절·없음은 참조 없음·효과 실패는 receipt 없음·4개 동시 실행은 효과 한 번과 receipt 한 행. 처리 사유 CHECK                                                                            |
| `apps/web/src/services/rooms/http.test.ts`                           | `closing: true` 통과, 없으면 속성 없음, `closing: false`는 형식 오류, 409 `room_closed_by_operator` 코드                                                                                                                                                                                                                                            |
| `crates/admin-server/src/domain/tests.rs`                            | 세 명령의 권한·감사 종류·대상·facts·사유, 대상 문자열 왕복과 잘못된 ID 거절                                                                                                                                                                                                                                                                         |

## Red 확인

- 프로토콜·명령 서비스·방 정책·실DB·운영자 도메인 시험을 구현 전에 써서 컴파일 실패(없는 `ReportResolution`·`resolve_result`·`RoomOperations`·`close_by_operator`·감사 종류)를 확인했다. 게임 웹 디코더 시험은 구현 전 1건 실패였다.
- 처리 사유 CHECK는 처음 `IN` 목록만 써서 `dismissed`에 사유 NULL이 통과했다. 실DB 시험 실패를 보고 NULL도 거절하게 고쳤다.
- 리뷰에서 같은 키를 동시에 보내면 메모리 효과가 두 번 실행될 수 있음을 찾았다. 시험에 "효과 한 번·답은 적용"을 더하고 lock을 잠시 뺀 상태에서 3회 모두 실패(효과 2회, 답 unchanged)를 확인한 뒤 키 단위 advisory lock을 넣었다.
- 로비 시험(`lobby_service.rs`)과 방 조치 실패(503) 단위 확인은 구현 뒤에 썼다.

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                                | 결과                                                                                                         |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| 웹 `lint`·`typecheck`·`types:check`·`build`·`build:admin`·분리 검사 | 통과                                                                                                         |
| 웹 `format:check`                                                   | 처음 `decode.ts` 줄바꿈 1곳 실패, prettier로 고친 뒤 통과(형식 검사·lint·typecheck·방 디코더 시험 다시 실행) |
| 게임 웹 단위 / 운영자 웹 단위                                       | 561 / 109 통과                                                                                               |
| `cargo fmt --check`·`clippy -D warnings`                            | 통과                                                                                                         |
| `cargo test --workspace` / 운영자 서버                              | 664 / 75 통과                                                                                                |
| 코어 커버리지                                                       | 96.95%                                                                                                       |
| 게임 서버 커버리지                                                  | 728 통과. 방 도메인 96.94%, 운영 명령 도메인 98.79%, 다른 도메인 모두 95% 이상, 서버 전체 93.29%             |
| 운영자 커버리지                                                     | 98 통과, 규칙 98.23%, 서비스 97.83%                                                                          |
| 게임 실DB(`--ignored`)                                              | 257 통과(신고 처리·메모리 명령 3개 포함). 동시성 시험은 따로 3회 반복해 통과                                 |
| 게임 브라우저 시험(새 DB) / 운영자 브라우저 시험                    | 176 / 12 통과                                                                                                |
| `deploy/tests` / `smoke.py --browser` / `admin_smoke.py`            | 47 통과 / PASS / PASS                                                                                        |
| `validate_docs.py` / Mermaid / `git diff --check`                   | 326 / 74 통과·0 실패 / 통과                                                                                  |

브라우저 시험은 `decode.ts` 줄바꿈을 고치기 전 빌드로 실행했다. 고친 것은 공백뿐이다.

## 남은 일

- 매치 무효(`match_void`)는 #311, 콘솔 신고 큐·방 화면은 #308, 게임 웹 닫힘 안내 8언어는 #309.
- 정책 문구는 초안이다. 법률 검토와 8언어 반영 전에는 운영에서 `LIAR_OPS_COMMANDS=enabled`를 켜지 않는다.
- 닫힌 방의 멤버가 방을 만들거나 참가하지 않고 1:1 대기로 가면, 10분 안의 다음 방 상태 조회 한 번은 여전히 닫힘 안내(409)를 받는다. 게임 웹이 이 안내를 어떻게 보여 줄지는 #309에서 정한다.
- 방 닫기·이름 초기화는 메모리 효과라 게임 서버가 다시 시작되면 receipt만 남는다. 방도 메모리에만 있으므로 함께 사라진다.
