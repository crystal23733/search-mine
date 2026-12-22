# #273 운영 조회 화면

[설계23 조회 화면](../design/23-operator-console.md#운영-조회-fr20)의 P2-4 부분이다. #270·#271·#272의 API를 화면으로 보인다. 진행률·연결 상태 열은 #278 뒤에 더한다.

## 만든 것

| 위치 | 역할 |
|---|---|
| `apps/admin-web/src/routes.ts` | 메뉴 네 묶음(운영·이용자·기록·관리), 첫 화면 대시보드, 상세 주소(`/players/{id}`, `/matches/{id}`)는 소문자 UUID만 열고 목록 메뉴를 현재 위치로 표시 |
| `services/api.ts`, `http-api.ts` | 조회 9개. 대시보드와 실시간 목록의 자동 갱신만 백그라운드 헤더를 붙인다 |
| `ui/useResource.ts` | 백그라운드 다시 읽기(기다리는 동안 값 유지, 실패해도 값 유지)와 10초 자동 갱신 |
| `ui/molecules/{Tile,Observed,Loaded}.tsx`, `ui/atoms/{AppLink,MatchId}.tsx` | 숫자 칸(없으면 "—"·자료 없음), 관측 시각과 30초 지연, 마지막 상태 표시, 화면 안 이동, 매치 ID 끝 6자리 강조 |
| `pages/Dashboard.tsx` | 관측 상태, readiness·입장·복구 격리, 실시간 숫자 5칸과 24시간 완료, 주간 NSM·D7(미완결·오래됨), 작업 요약 |
| `pages/Live.tsx` | 진행 매치·방 목록, 50개씩 처음/다음, 갱신해도 같은 쪽 유지, 명령 버튼 없음 |
| `pages/{Players,Player,Match,Dailies,Jobs}.tsx` | 검색(화면 상태에만 보관), 이용자 상세(감사 안내·화면에 없는 정보), 매치 상세(봇·삭제된 계정), 데일리 기록, 작업별 마지막 성공·실패 |
| `locales/{ko,en}.json`, `styles.css` | 문구와 운영 테마 스타일. 숫자와 시각은 언어와 무관하게 24시간제 |
| `crates/admin-server/examples/admin_fixture.rs` | 브라우저 시험용 게임 자료(계정·매치·데일리·작업·지표)와 실시간 대역. 대역은 `/__fixture/live/{up,down}`으로 끊을 수 있다 |

## 시나리오와 시험

| 시험 | 확인 내용 |
|---|---|
| `test/reads.test.tsx` | 대시보드가 첫 화면이고 숫자·관측 시각을 보임, 10초마다 백그라운드로 다시 읽음, 35초면 지연, 다시 읽기 실패 때 마지막 상태 표시. 게임 서버 응답 없음·격리 중·집계 없음은 0이 아니라 "—"와 이유. 주간 지표 완결·미완결·오래됨, D7 계산 중과 비율. 작업 "기록 없음"과 실패 구분. 실시간 목록의 끝 6자리·봇·닉네임 없음·명령 버튼 없음·쪽 이동과 갱신, 게임 서버 무응답과 격리 안내. 검색은 요청할 때만·공백 무시·더 보기·매치 링크·결과 없음과 잘못된 검색어 구분, 상세의 감사 안내·없는 계정 문구, 잘못된 주소는 요청 없이 "없는 화면". 매치 상세의 봇·삭제된 계정·공동 순위. 데일리는 고른 날만 읽음. 빈 응답은 빈 표 대신 문장. viewer 메뉴 |
| `test/http-api.test.ts` | 9개 조회의 주소와 인코딩, 백그라운드 헤더는 자동 갱신에만 |
| `test/console.test.tsx` | 로그인 뒤 첫 화면이 대시보드 |
| `tests/e2e/admin/console.spec.ts` | 실제 운영자 API·PostgreSQL로: 대시보드 숫자·관측·지표·작업, 게임 서버를 끊으면 15초 안에 "응답 없음·마지막 관측"과 "—", 실시간 목록에서 방 이름의 HTML이 글자로만 보임, 참가자→이용자 상세→매치 상세 이동, 잘못된 검색어 안내와 닉네임 검색(주소에 검색어 없음), 데일리 기록, 작업 "기록 없음", 상세 열람마다 감사 1건. 모든 화면 본문에 seed·replay 표시·provider subject가 없음. 360·390·1024px에서 새 화면 4개도 가로 넘침 없음. moderator·viewer 메뉴 |

## Red 확인

- 화면을 만들기 전 새 시험 20개 실패(로그인 뒤 첫 화면 시험 포함).
- 데일리·상세 시험은 화면이 그려진 뒤 응답이 오는 순서를 기다리도록 고쳤다(화면 버그 아님).
- 브라우저 시험에서 매치 상세 기대값이 seed 자료와 달라(공동 순위 아님) 기대값을 고쳤고, 다음 시험이 이전 화면 위치에 기대던 것을 고쳤다.
- 코드 리뷰에서 검색이 도는 중 Enter로 다시 제출하면 결과를 먼저 지운 뒤 거절되어, 앞 검색의 답이 새 검색어의 답처럼 보이는 문제를 찾았다. 시험을 먼저 추가해 실패를 확인하고, 진행 중에는 새 검색을 시작하지 않게 하고 결과 영역 이름에 검색어를 넣었다.

## 실행한 검사 (로컬, 2026-12-22)

GitHub Actions가 꺼져 있어 모두 로컬에서 실행했다.

| 검사 | 결과 |
|---|---|
| `yarn format:check`, `lint`, `typecheck`, `types:check` | 통과 |
| `yarn test` | 게임 웹 485, 운영자 웹 81 통과. 운영자 웹 줄 커버리지 95.51% |
| `yarn build`, `build:admin`, `check-operator-separation.mjs --require-builds` | 통과, 콘솔과 게임 빌드 분리 |
| `yarn test:e2e:admin` (실제 PostgreSQL) | 10/10 통과 |
| `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings` | 통과 |
| `cargo test --locked --workspace` | 580 통과 |
| `cargo test -p liar-admin-server -- --include-ignored` | 60 통과 |
| `deploy/tests/admin_smoke.py`, 배포 단위 시험 | PASS, 47 통과 |
| `validate_docs.py`, Mermaid, `git diff --check` | 310 문서, 73/0, 통과 |

서버 제품 코드는 바꾸지 않아(브라우저 시험 fixture만 변경) 게임 DB 시험·서버 커버리지·게임 smoke는 다시 돌리지 않았다. admin_smoke는 검색 수정 직전 트리로 돌렸고, 수정 뒤 웹 검사와 브라우저 시험을 다시 돌렸다.

## 남은 것

- 진행률·연결 상태 열과 무효 종료 같은 명령 버튼은 #278과 P3에서 더한다.
- 대시보드의 점검·기능 스위치·신고 큐·최근 감사 칸은 그 기능이 생길 때 더한다(없는 기능은 표시하지 않는다).
- 실제 tailnet과 운영 서버에서의 확인은 P6에서 한다.
