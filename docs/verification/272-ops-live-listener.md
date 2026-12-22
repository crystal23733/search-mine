# #272 게임 서버 실시간 현황 내부 listener

[설계23 내부 listener 계약](../design/23-operator-console.md#내부-listener-계약-272)의 P2-3 부분이다. 화면은 #273, 좌석별 진행률과 연결 상태는 #278에서 만든다.

## 만든 것

| 위치 | 역할 |
|---|---|
| `crates/ops-protocol/src/signing.rs` | `ops_keys` 파일 읽기, HMAC-SHA256 서명과 확인(±30초, 소문자 UUID 요청 ID, 키 version, 본문 해시). 키는 메모리에서 지운다 |
| `crates/ops-protocol/src/live.rs` | 경로 세 개와 응답 형태: 현황 숫자, 방 목록(초대 코드 없음), 진행 매치(종류·경과 초·계정 ID). 보드·지뢰·seed·게이지·lie는 형태에 없다 |
| `crates/server/src/{rooms,lobby,online}` | 잠금 아래에서 세기만 하는 읽기. 매치 액터에 메시지를 보내지 않고 DB도 읽지 않는다 |
| `crates/server/src/operations/{live,listener}.rs` | `LiveSource`와 listener. 동시 4개(넘으면 바로 503) → 2초 → 본문 8KiB → 서명 순서로 막고, 같은 헤더가 두 번 오면 거절한다 |
| `crates/server/src/main.rs` | `LIAR_OPS_BIND`·`LIAR_OPS_KEYS`가 둘 다 있을 때만 내부 주소를 연다. 하나만 있으면 시작하지 않는다 |
| `crates/admin-protocol`, `crates/admin-server` | `HttpLiveFeed`(redirect·proxy 없음, 2초, 256KiB), 대시보드 `live`, `GET /api/live/rooms`·`/api/live/matches`(`read_operations`, 복구 중 423, 응답 없으면 503 `live_unavailable`), 닉네임은 `ops_read.account_lookup`에서 한 번에 |
| `apps/admin-web` | 새 오류 코드와 ko/en 문구. 화면은 #273 |
| `deploy/compose.yml`, `deploy/admin/*`, `deploy/entrypoint.sh` | 게임 쪽 `ops` 망(internal)과 별칭 `ops-listener`, `ops_keys` 비밀. 콘솔 API는 `admin-api` 별칭(관리망 주소)에만 bind |

## 시나리오와 시험

| 시험 | 확인 내용 |
|---|---|
| `ops-protocol` 단위 | 서명이 맞으면 통과, 시각 31초 차이·모르는 키·다른 경로·바뀐 본문·대문자 요청 ID·헤더 누락은 각각 다른 거절, 키 파일 형식 오류, 응답 직렬화 형태 |
| `tests/rooms_policy.rs`, `lobby_policy.rs`, `board_pool.rs` | 방을 ID 순 50개씩 나누고 초대 코드가 없음, 대기 인원과 코드 방 수, 준비된 보드 수와 한도 |
| `tests/lobby_service.rs` | 실제 대기열·방·매치 흐름에서 숫자와 진행 매치(1:1·봇·다인, 봇 좌석은 null)를 메모리에서만 읽음 |
| `tests/ops_listener.rs` | 서명 없음·틀림·만료·두 번 온 헤더는 401, 없는 경로 404, 다른 메서드 405, 잘못된 cursor 400, 원천 실패 503, 8KiB 초과 413, 동시 5번째는 바로 503, 2초 넘으면 503, 50개 연결이 8번씩 보내는 동안 공개 `/health/live`가 500ms 안에 응답, 설정은 둘 다 있거나 둘 다 없음 |
| `admin-server` 도메인 단위 | cursor는 소문자 UUID만, 게임 서버가 보낸 계정 ID·좌석 수·페이지 크기 검사, 닉네임 붙이기 |
| `admin-server/tests/live.rs` | 서명을 확인하는 대역 listener로: 대시보드 available과 관측 시각, 응답이 끊기면 마지막 관측 시각만(옛 숫자 없음), 처음부터 없으면 null, 조회 view는 계속 읽힘. 목록은 viewer 허용·복구 중 423(게임 서버에 묻지도 않음)·닉네임(없는 계정과 봇은 null)·감사 없음·잘못된 cursor 400. 503·과대 응답·redirect·깨진 JSON·이상한 계정 ID·3초 지연은 모두 2.9초 안에 503 `live_unavailable`, redirect가 가리키는 곳은 한 번도 불리지 않음, 다른 키로 서명하면 거절 |
| `admin-server/tests/access.rs` | 역할 표에 새 두 경로: 복구 확인 중인 DB에서 viewer·moderator·owner 모두 423, 세션 없이는 401 |
| `deploy/tests/smoke.py` | 실제 게임 이미지에서 Python으로 따로 만든 서명이 통과(설계 문자열과 Rust 구현이 일치), 서명 없음·다른 경로 서명은 401, `ops` 망은 internal이고 `server`만 붙음 |
| `deploy/tests/admin_smoke.py` | 두 스택 사이에서 콘솔 API 컨테이너가 같은 `ops_keys`로 실제 게임 서버를 읽음. `ops` 망에서 3100은 게임 서버만 열리고 콘솔 두 컨테이너는 닫힘, `app`·`db`·`outbound` 망에서 게임 서버 3100은 닫힘, `ops_keys`를 가진 운영자 서비스는 API뿐 |

## Red 확인

- 서명 시각 검사와 키 version 선택을 망가뜨린 상태에서 `ops-protocol` 시험 2개 실패.
- listener의 서명 확인을 끈 상태에서 `ops_listener` 시험 2개 실패. `try_acquire`를 기다리는 `acquire`로 바꾼 상태에서 동시 상한 시험 실패.
- 콘솔 HTTP 클라이언트가 redirect를 3번까지 따라가게 바꾼 상태에서 응답 거절 시험 실패(함정 주소가 불림).
- 실시간 목록에서 복구 확인을 뺀 상태에서 목록 시험 실패(423 대신 게임 서버에 물어봄).
- 응답이 끊겼을 때 옛 숫자를 남기게 바꾼 상태에서 대시보드 시험 실패.
- 화면 오류 코드 목록에 새 코드를 넣기 전 `yarn typecheck`가 실패.

## 실행한 검사 (로컬, 2026-12-22)

GitHub Actions가 꺼져 있어 모두 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 580개 통과 |
| `migrate` 후 `cargo test -p liar-server --test postgres -- --ignored` | 237개 통과 |
| `cargo test -p liar-admin-server -- --include-ignored` | 60개 통과(새 `live` 3개, 접근 표 두 줄, 대시보드 필드 확인 포함) |
| 게임 서버 커버리지(`scripts/check_auth_coverage.py`) | 모든 도메인 95% 이상, 서버 전체 92.86%. 새 파일: listener 99.22%, `operations/live.rs` 100%, 방 목록 99.17% |
| 운영자 커버리지(`scripts/check_admin_coverage.py`) | 규칙 99.44%, 서비스 98.20%. 서명 99.74%, 콘솔 HTTP 피드 98.55%, `LiveService` 94.34% |
| `yarn types:check`, `format:check`, `lint`, `typecheck`, `test` | 통과(485개 + 56개) |
| `yarn build`, `build:admin`, 운영자 분리 검사, `yarn test:e2e:admin` | 통과(브라우저 9/9) |
| `deploy/tests/smoke.py --browser` | 통과. 실제 게임 이미지에서 Python 서명이 통과하고 서명 없음·다른 경로 서명은 401 |
| `deploy/tests/admin_smoke.py` | 통과. 망 허용/거절 18건(새 `ops` 6건 포함), 콘솔 API 컨테이너에서 같은 키로 게임 서버를 읽음, 두 스택 독립 |
| `deploy/tests/backup_smoke.py` | 통과(게임 compose의 새 비밀·망과 함께) |
| 배포 단위 시험 | 47개 통과 |
| 문서 검사·Mermaid | 통과(73개, 실패 0) |

게임 화면은 바꾸지 않아 `yarn test:e2e`는 실행하지 않았다.

## 남은 것

- 좌석별 진행률(공개 칸 비율)과 연결 상태는 #278에서 매치 액터가 직접 게시하게 만든다. 이번에는 액터에 묻지 않는 값만 냈다.
- 실시간 화면은 #273에서 만든다.
- 컨테이너 시험에는 운영자 로그인이 없어 대시보드 API를 실제 세션으로 부르지는 않았다. 콘솔 API 컨테이너가 설정(`LIAR_ADMIN_OPS_URL`·키 파일)을 읽고 정상 시작한 것, 같은 컨테이너 망과 키로 서명한 요청이 통과한 것까지 확인했고, Rust 피드 자체는 서명을 확인하는 대역 listener로 시험했다.
- 실제 tailnet과 운영 서버에서의 확인은 P6(사용자 외부 입력)에서 한다. 게임 비밀 폴더에 `ops_keys`를 새로 만들어야 하며 [운영 안내](../workflow/operator-console.md#2-비밀-파일)에 생성 명령을 적었다.
