# #311 매치 무효 명령과 운영 조치 무효 표시

[설계23 매치 무효 명령 계약](../design/23-operator-console.md#방매치-운영-fr24)과 FR24·TS54의 서버·게임 웹 단계 기록이다. owner가 진행 중인 1:1 매치·봇전·다인 라운드를 운영 조치로 무효 종료하면, 서버 장애 abort와 같이 승패·순위 없이 끝나고 플레이어에게는 "운영 조치로 무효"가 8언어로 보인다. 콘솔 버튼과 끝 6자리 재입력은 #308이다.

## 만든 것

| 위치                                                                                                                       | 역할                                                                                                                                                                                            |
| -------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core/src/game.rs`, `game/multiplayer.rs`                                                                           | 종료 사유 `OperatorVoid`와 `void(now) -> Result<bool, _>`. 이미 끝났으면 거짓이고 그 끝을 바꾸지 않는다. 다인 라운드는 순위·승자 없음                                                           |
| `crates/protocol/src/game.rs`, `rounds.rs`                                                                                 | 공개 사유 `operator_void`, `outcome: abort`, `completed: false`, 단계 `aborted`                                                                                                                 |
| `crates/ops-protocol/src/{commands,lib}.rs`                                                                                | `match_void{match_id, reason}`(사유 `cheating_suspected`·`abusive_play`·`stuck_match`), owner·제재 묶음. 권한 `void_matches`(owner, 재인증)                                                     |
| `crates/server/src/online/{runtime,actor,state,round_actor,round_state}.rs`                                                | registry가 1:1 매치·다인 라운드를 찾아 actor 우편함으로 무효 요청을 보내고 actor 안에서 답한다. 끝난 뒤에는 보통 종료와 같이 저장·종료 화면. 시작 전 라운드는 취소와 같이 기록을 버린다         |
| `crates/server/src/operations/{commands,command_store,live}.rs`, `main.rs`                                                 | `void_result`(무효로 끝냄 applied / 이미 무효 unchanged / 다른 끝 conflict / 없음 not_found), `MatchOperations` 포트(2초 제한), 메모리 효과를 비동기로 바꿈. 메모리에 없으면 저장된 결과로 판단 |
| `crates/server/src/{online/postgres,results/postgres,results/model,online/race_journal_postgres}.rs`                       | 저장·읽기 사유 `operator_void`, 개인 결과와 다인 자리 결과는 `abort`                                                                                                                            |
| `migrations/202612240005_operator_void.sql`                                                                                | 결과 사유·제품 이벤트 `end_reason` 제약에 `operator_void`, 운영 최근 활동의 중단 매치에 포함                                                                                                    |
| `crates/admin-protocol`, `crates/admin-server/src/domain`, `examples/admin_fixture.rs`, `apps/admin-web/src/locales`       | 감사 `match.void`(대상 match, 사유만), 매치 종료 사유 표시, 권한 연결, ko/en 문구                                                                                                               |
| `apps/web/src/services/{online,rooms}/decode.ts`, `pages/round-outcome.ts`, `pages/RoomRound.tsx`, `locales/*/common.json` | 디코더가 새 사유를 받음(자세한 정보 없는 결과는 서버 장애만), 방 결과의 무효 표시, `match.reason.operator_void` 8언어                                                                           |

## 시나리오와 시험

| 시험                                                                    | 확인 내용                                                                                                                                                                                                                |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `crates/core/tests/game.rs`, `multiplayer.rs`                           | 진행·카운트다운 중 무효는 한 번만 끝내고 승자 없음, 두 번째 무효·뒤의 abort는 끝을 바꾸지 않음, 먼저 끝난 매치는 그대로, 뒤로 간 시각 거절. 라운드 순위 없음·이후 기권 거절                                              |
| `crates/protocol/tests/game.rs`, `rounds.rs`                            | 두 자리 모두 `aborted`·`abort`·미완료, 직렬화 사유와 필드 세 개뿐. 라운드 세 자리 모두 순위·승자 없음                                                                                                                    |
| `crates/ops-protocol/tests/match_void.rs`, `commands.rs`                | 직렬화 왕복, owner·제재 묶음·대상, nil·다른 사유·누락·추가 필드 거절, 권한의 역할·재인증                                                                                                                                 |
| `crates/server/tests/match_void_commands.rs`                            | 판정 표, owner 무효는 메모리 효과만 쓰고 계정 제외 없음, receipt 재생은 다시 실행하지 않음, moderator 403·`operations` 꺼짐·포트 없음/불가 503                                                                           |
| `crates/server/tests/online_actor.rs`                                   | 1:1 무효: 두 연결에 종료 화면, 결과 한 번 저장(사유·경과·모두 abort), 다시 무효는 이미 무효, 없는 ID, 명령 포트도 같은 답, 시간이 다 된 매치는 다른 끝                                                                   |
| `crates/server/tests/round_actor.rs`                                    | 진행 중 라운드 무효: 네 자리 종료 화면·순위 없음·한 번 저장, 메모리에서 빠지면 없음. 시작 전 무효는 기록을 버림                                                                                                          |
| `crates/server/tests/postgres/match_void.rs` (실DB)                     | 무효 결과 저장·중복·개인 결과 읽기·제품 이벤트 사유, 승자를 적은 무효 행은 읽기에서 막힘, 다인 라운드 저장의 자리 abort·순위 없음. 메모리에 없는 매치를 저장 결과로 판단(무효 unchanged·다른 끝 conflict·없음 not_found) |
| `crates/admin-server/src/domain/tests.rs`, `tests/lookup.rs`            | 권한 `void_matches`·재인증·감사 종류와 대상 왕복. 대시보드 중단 매치에 무효 포함, 매치 상세 사유                                                                                                                         |
| `apps/web/src/services/online/*.test.ts`, `pages/round-outcome.test.ts` | 게임 보기·개인 결과의 무효 디코딩, 자세한 정보 없는 무효 거절, 방 결과의 abort 표시와 문구 키, 8언어 키 일치(번역 계약 시험)                                                                                             |

## Red 확인

- 코어·프로토콜·ops-protocol·서버 명령·registry(1:1·진행 중 라운드)·운영자 도메인 시험을 구현 전에 써서 컴파일 실패(없는 `void`·`OperatorVoid`·`MatchVoid`·`VoidReason`·`VoidOutcome`·감사 종류)를 확인했다.
- 실DB 시험은 migration 전에 실행해 결과 저장이 `Unavailable`로 실패하는 것을 확인했다. "승자를 적은 무효는 저장에서 거절"이라는 처음 기대는 틀려(저장은 actor 상태를 믿고 읽기가 막는다) 읽기 거절 확인으로 고쳤다.
- 웹 디코더 시험 2건과 방 결과 시험(모듈 없음)이 구현 전에 실패했다. 온라인 디코더의 두 번째 사유 목록을 빠뜨린 것도 이 시험이 잡았다.
- ops-protocol의 기존 시험은 `match_void`가 아직 없는 명령이라 거절된다고 기대해 실패했다. 잘못된 사유로 바꿨다.
- 시작 전 라운드 무효 시험, 명령 포트 확인, 운영자 대시보드 확장은 구현 뒤에 썼다.

## 실행한 검사 (로컬, 2026-12-24)

GitHub Actions는 사용자 지시로 꺼져 있어 로컬에서 실행했다.

| 검사                                                              | 결과                                                                                                                                                    |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 웹 `lint`·`types:check`·`build`·`build:admin`·분리 검사           | 통과                                                                                                                                                    |
| 웹 `format:check`·`typecheck`                                     | 처음 실패(새 파일 형식, 방 결과 문구 키의 반환 타입이 `string`). 고친 뒤 형식·타입·lint·단위 시험·빌드를 다시 실행해 통과                               |
| 게임 웹 단위 / 운영자 웹 단위                                     | 564 / 109 통과                                                                                                                                          |
| `cargo fmt --check`·`clippy -D warnings`·wasm 검사·타입 생성 확인 | 통과                                                                                                                                                    |
| `cargo test --workspace` / 운영자 서버                            | 676 / 76 통과                                                                                                                                           |
| 코어 커버리지                                                     | 전체 검사 안에서는 79.28%로 나왔다(이전 측정 파일이 섞인 것으로 보인다). 같은 명령을 따로 다시 실행해 96.97%(`game.rs` 98.04%, `multiplayer.rs` 96.73%) |
| 게임 서버 커버리지                                                | 736 통과. 매치 도메인 99.04%, 운영 명령 도메인 98.91%, 다른 도메인 모두 95% 이상, 서버 전체 93.32%                                                      |
| 운영자 커버리지                                                   | 101 통과, 규칙 98.25%, 서비스 97.83%                                                                                                                    |
| 게임 실DB(`--ignored`)                                            | 259 통과(매치 무효 2개 포함)                                                                                                                            |
| 게임 브라우저 시험(새 DB) / 운영자 브라우저 시험                  | 176 / 12 통과                                                                                                                                           |
| `deploy/tests` / `smoke.py --browser` / `admin_smoke.py`          | 47 통과 / PASS / PASS                                                                                                                                   |
| `validate_docs.py` / Mermaid / `git diff --check`                 | 327 / 74 통과·0 실패 / 통과                                                                                                                             |

브라우저 시험은 타입 표기·줄바꿈을 고치기 전 빌드로 실행했다. 고친 것은 반환 타입 표기와 공백뿐이라 실행 코드는 같다.

## 남은 일

- 콘솔의 무효 버튼·끝 6자리 재입력·재인증 화면은 #308.
- 시작 전에 무효로 끝난 다인 라운드는 결과를 남기지 않는다(시작 전 취소와 같음). receipt는 `applied`로 남는다.
- 정책 문구는 초안이다. 법률 검토와 8언어 반영 전에는 운영에서 `LIAR_OPS_COMMANDS=enabled`를 켜지 않는다.
