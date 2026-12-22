# #278 진행 매치의 자리별 진행

[설계23 자리별 진행](../design/23-operator-console.md#운영-조회-fr20)과 TS48 ①의 구현 기록이다. 운영자가 P3 무효 종료 전에 멈춘 판을 알아보도록 진행 매치 목록에 자리별 연 안전 칸 수와 연결 상태를 더했다.

## 만든 것

| 위치                                                                | 역할                                                                                                                                                                                                       |
| ------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core/src/board.rs`                                          | `BoardSpec::safe_total`: 공개 규칙만으로 안전 칸 총수 계산. `Board::safe_total`도 이것을 쓴다                                                                                                              |
| `crates/core/src/game/multiplayer.rs`                               | `RaceEngine::public_progress`: 모든 자리를 다른 자리가 보는 그대로(진행·포기) 돌려준다                                                                                                                     |
| `crates/ops-protocol/src/live.rs`                                   | `LiveMatch.safe_cells`·`seats`(`LiveSeat`, `SeatConnection`). 두 필드는 없으면 기본값으로 읽어 따로 배포한 옛 쪽과 섞여도 읽힌다                                                                           |
| `crates/server/src/online/state.rs`, `round_state.rs`               | 1:1은 각 자리의 상대 화면에 있던 진행·재연결 여부, 다인은 코어의 `public_progress`로 요약을 만든다                                                                                                         |
| `crates/server/src/online/actor.rs`, `round_actor.rs`, `runtime.rs` | actor는 한 단계의 판정·전송 뒤 요약이 바뀌었을 때만 핸들의 공유 칸에 쓴다. 핸들은 첫 요약을 갖고 시작한다. 목록은 레지스트리 잠금 아래에서 참조만 복사하고, 잠금을 놓은 뒤 쪽에 든 매치의 공유 칸만 읽는다 |
| `crates/admin-protocol`, `crates/admin-server/src/domain/lookup.rs` | 참가자에 `opened_safe`·`connection`, 매치에 `safe_cells`. 자리 수가 다르거나 총수 없이 진행이 오거나 총수를 넘거나 총수가 0이면 그 쪽 전체를 `live_unavailable`로 본다                                     |
| `apps/admin-web/src/pages/Live.tsx`, 문구·스타일                    | 참가자 칩 옆에 "연 칸 / 총수", 재연결 중(경고색)·나감 표시. 진행이 없으면 "—". 화면 낭독기는 "열린 안전 칸"을 함께 읽는다                                                                                  |

## 시나리오와 시험

| 시험                                                                                            | 확인 내용                                                                                                                                                                |
| ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `crates/core/tests/multiplayer.rs` `public_progress_is_what_the_other_seats_already_see`        | 처음·칸 열기·연결 끊김·포기 뒤마다 각 자리 요약이 다른 모든 자리의 화면에 있는 그 자리와 같다. 연 자리만 늘고 다른 자리는 그대로                                         |
| `crates/core/tests/board.rs`                                                                    | 안전 칸 총수가 규격만으로 정해지고 보드와 같다                                                                                                                           |
| `crates/server/tests/online_actor.rs` `operators_see_each_seat_exactly_as_its_opponent_does`    | 핸들은 시작부터 요약을 가진다. 칸을 열면 운영자 목록의 그 자리가 상대 화면의 값과 같아지고, 소켓을 잃으면 재연결 중, 다시 붙으면 연결됨. 목록은 actor에 묻지 않고 읽는다 |
| `crates/server/tests/round_actor.rs` `operators_see_every_seat_of_a_race_as_the_other_seats_do` | 4인 판의 시작 화면과 같은 값, 한 자리 소켓 끊김은 재연결 중, 방을 떠난 자리는 나감                                                                                       |
| `crates/server/tests/ops_listener.rs`                                                           | 서명된 listener 응답에 `safe_cells`·`seats`가 그대로 나간다                                                                                                              |
| `crates/ops-protocol` 형태 시험                                                                 | JSON 모양과, 두 필드가 없는 옛 응답도 읽히는 것                                                                                                                          |
| `crates/admin-server/src/domain/tests.rs`                                                       | 자리별 전달, 옛 응답은 null, 맞지 않는 진행 다섯 경우는 쪽 전체 unavailable                                                                                              |
| `crates/admin-server/tests/live.rs`                                                             | 실제 HTTP로 새 형식(봇 판)과 옛 형식(다인 판)이 한 쪽에 섞여도 각각 값과 null로 옮겨진다                                                                                 |
| `apps/admin-web/test/reads.test.tsx`                                                            | 칩의 진행·재연결 중(경고)·나감, 진행 없음은 "—"                                                                                                                          |
| `tests/e2e/admin/console.spec.ts`                                                               | 실제 운영자 API·PostgreSQL로 실시간 화면에 자리별 진행과 재연결 중이 보이고, 360px에서 가로 넘침이 없다                                                                  |

## Red 확인

- 코어·프로토콜·서버·운영자·화면 시험을 먼저 쓰고 컴파일 실패 또는 기대값 실패를 확인했다.
- 코어 시험의 첫 가정(시작할 때 연 칸 0)이 틀렸다. 자리마다 같은 시작 영역이 열려 있으므로 전후 비교로 고쳤다.
- actor의 공유 칸 쓰기(`share`)를 빼면 1:1·다인 서버 시험이 각각 실패하는 것을 확인하고 되돌렸다.
- 브라우저 시험에서 360px 실시간 화면이 51px 넘쳤다. 스크롤되는 표 안의 화면 낭독기용 숨은 글자가 위치 기준을 표 밖에서 잡아 페이지 끝을 넘었다. 표 스크롤 상자를 위치 기준으로 만들어 고쳤다.

## 실행한 검사 (로컬, 2026-12-22)

GitHub Actions가 꺼져 있어 모두 로컬에서 실행했다.

| 검사                                                                                        | 결과                                                                       |
| ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과                                                                       |
| `cargo test --locked --workspace`                                                           | 585 통과                                                                   |
| `cargo check -p liar-wasm --target wasm32-unknown-unknown`, 두 `export-*-types -- --check`  | 통과                                                                       |
| 코어 커버리지 (`--fail-under-lines 95`)                                                     | 줄 96.95%                                                                  |
| 게임 DB 시험 (`--test postgres -- --ignored`)                                               | 237 통과                                                                   |
| 게임 서버 커버리지 (`--include-ignored`, `check_auth_coverage.py`)                          | 657 통과, 영역 모두 95% 이상(Match 99.00%, Operations 98.39%), 전체 93.07% |
| 운영자 서버 시험·커버리지 (`check_admin_coverage.py`)                                       | 61 통과, 규칙 99.47%, 서비스 98.22%                                        |
| `yarn format:check`·`lint`·`typecheck`·`types:check`                                        | 통과                                                                       |
| `yarn test`                                                                                 | 게임 웹 485, 운영자 웹 83 통과                                             |
| `yarn build`·`build:admin`·분리 검사                                                        | 통과                                                                       |
| `yarn test:e2e:admin` (실제 PostgreSQL)                                                     | 10/10                                                                      |
| `deploy/tests/smoke.py --browser`, `admin_smoke.py`, 배포 단위 시험                         | PASS, PASS, 47 통과                                                        |
| `validate_docs.py`, Mermaid, `git diff --check`                                             | 313 문서, 74/0, 통과                                                       |

게임 서버 커버리지를 처음 잴 때 코어 커버리지와 동시에 돌려 같은 측정 폴더를 서로 지워 숫자가 낮게 나왔다. 단독으로 다시 재서 위 값을 얻었다. 커버리지 측정은 한 번에 하나만 돌린다.

## 남은 것

- 무효 종료 같은 명령은 P3에서 한다. 이 목록은 그 전에 멈춘 판을 알아보는 용도다.
- 실제 tailnet과 운영 서버에서의 확인은 P6에서 한다.
