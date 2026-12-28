# 설계 리뷰·승인 체크리스트

> #349 FR17~19·NFR07/08·TS28/30/37~42/46 → [환경별 실행 파일](02-deployment-network.md#운영체제별-실행-파일-349) → [검증](../verification/349-platform-launchers.md). 로컬 테스트와 배포 설정 분리, OS별 호출, 시험용 인증·DB 고립, 운영 종료 순서를 확인한다.

#280 FR03/04/05/08/09/11/17/18·NFR02/03/06/08·TS56/TS57/TS58 → [설계24](24-signal-mines-art.md)·[ADR0113](../adr/0113-signal-mines-art.md) → BoardRenderer 공개 셀/DOM·FX/모션 축소/8언어/정적 캐시·표시 실패/PC 모바일 검수. 설계 기록. #282 제품 구현 → [검증282](../verification/282-signal-mines-art.md), 실기기 검수는 #223·#26·#27과 연계한다.

> 2026-12-27 #347 NFR02·NFR08·TS30 → [ADR0117](../adr/0117-date-library-jiff.md)·[설계12 공급망](12-security.md#공급망과-운영) → 관리 중단된 chrono를 jiff로 바꾸고 Rust 감사는 경고도 실패로 본다. 데일리 seed는 날짜 문자열에서 나와 바뀌지 않는다. 같은 이슈에서 구현·검증 → [검증347](../verification/347-replace-chrono.md).

> 2026-12-27 #340 NFR02·NFR07·TS55 → [ADR0116](../adr/0116-operator-audit-and-passkey-retention.md)·[설계23 보존](23-operator-console.md#보존) → 운영자 서비스가 1시간마다 1년 지난 감사(`SECURITY DEFINER` 함수, 시각은 DB)와 1년 넘게 비활성인 운영자의 패스키를 표마다 1000행까지 지운다. 같은 이슈에서 구현·검증 → [검증340](../verification/340-operator-retention.md).

> 2026-12-27 #335 NFR02·TS20 → [ADR0115](../adr/0115-security-response-headers.md)·[설계12 보안 응답 헤더](12-security.md#보안-응답-헤더) → 두 nginx의 HSTS(게임은 공개 origin이 있을 때만)·COOP·Permissions-Policy. 같은 이슈에서 구현·검증 → [검증335](../verification/335-security-headers.md).

> 2026-12-27 #321 FR19·US19/20·TS46/47 → [ADR0114](../adr/0114-operator-passkey-only-sign-in.md)·[설계23 운영자 인증](23-operator-console.md#운영자-인증) → 운영자 Google OIDC 제거, 초대 코드·사용자 이름 없는 패스키·복귀 초대. 설계 기록. #322 제품 구현.

> 2026-12-21 운영자 콘솔: [설계23](23-operator-console.md)·[ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)·[운영자 콘솔 PRD](../product/22-operator-console-PRD.md). FR19~24·US19~30·TS46~55를 추가한다. 설계 기록이며 구현은 P1~P6 단계 이슈로 검증한다.

| 요구 / 이야기 | 설계 | 시나리오 / 실제 검증 경계 |
|---|---|---|
| FR19 · US19/20/30 운영자 접근·역할·감사 | 23·22·ADR0111/0112·12/17 | TS46 접근 계층·TS47 초대/역할/재인증·TS55 감사/독립성/배포 경계 · AuthService/PasskeyVerifier/AuditService/실PG·HTTPS·Playwright |
| FR20 · US21/22 운영 조회 | 23·07/16 | TS48 최소 정보/격리/역할 SELECT 거절 · ReadModel/ops listener/실PG·DTO 검사 |
| FR21 · US23/24/25 제재·기록 | 23·06/07/20 | TS49 SanctionGate 전 진입점/진행 판 유지/8언어·TS50 순위 무효화 · 실PG·HTTPS·WS·browser |
| FR22 · US26/27 신고 | 23·07/09 | TS51 참여 관계/중복/상한/cascade · ReportService/실PG·browser |
| FR23 · US28/29 공지·점검·스위치 | 23·ADR0096·11/16 | TS52 AdmissionGate/8언어/플레이 중 비표시·TS53 스위치 CAS/광고 fail-closed · paused Clock·실WS |
| FR24 · US30 방·매치 운영 | 23·20 | TS54 방 종료/이름 초기화/무효 종료·비밀 미노출 · RoomService/실WS·PG |

> 2026-11-21 새 사용자 범위: [2~4인 방 설계20](20-multiplayer-rooms.md)·[ADR0110](../adr/0110-multiplayer-rooms-and-rankings.md). FR17/18·TS37~45를 추가한다. 기존1:1 구현과 새로운 다인전 구현 예정/검증을 구분한다.

| 요구 / 이야기 | 설계 | 시나리오 / 실제 검증 경계 |
|---|---|---|
| FR17 · US17 공개/초대 방 | 20·ADR0110·06/09 | TS37 목록/초대·TS38 membership·TS39 준비/시작·TS42 재대결·TS43 권한/최소 공개 · RoomPolicy/RoomService/Auth/실HTTP·WS |
| FR18 · US18 다인 순위/공격 | 20·ADR0110·03/04/05/07 | TS40 단일 core·무작위 공격/반사·TS41 순위/이탈 · RuleEngine/RandomSource/ResultRepository/실PG |
| FR01~18/NFR01~08 | 20·08/10/11/12/13/14/16/17 | TS44 8언어/PC·모바일/광고0/PWA·TS45 수용량/장애/기존 호환 · native/WASM/실DB/WS/browser/운영 출구 |


> 2026-11-21 정합성 검토: [초기 대비 변경·현행 계약·남은 출구](19-design-evolution.md). 승인 상태는 approved이며 최신 사용자 위임에 따라 에이전트가 리뷰·검사·병합한다. 실제 OAuth/CMP·정책/번역·PWA 기기·호스트/매체·성능·사람 관찰은 별도 출시 조건이다.

## 현재 변경 영역의 추적

| 요구 / 시나리오 | 현행 계약과 실제 테스트 경계 | 구현 근거 / 미완료 출구 |
|---|---|---|
| FR01/09/10/11/13 · TS17/18/19/20/21/24/26/29/35/36 | 내 정보90일 조회·파일/PNG 제거·선택적 InstallPort | [#178](../verification/178-my-info-pages.md)·[#221](../verification/221-installable-pwa.md), 실제 기기 #223 |
| FR12/13/16 · TS18/20/23/24/25/29/31/35 | Google shared client의 pause 태그와 광고 요청 분리·보호 문서 새 탐색·현재 세션 명시 선택/TCF·같은 transaction 수집 | [ADR0107](../adr/0107-google-cmp-bootstrap.md)·[ADR0109](../adr/0109-current-session-google-consent-evidence.md)·[#235](../verification/235-public-launch-wiring.md), 운영 #147 |
| FR10 · TS18/20/26/30 | prepare ACK 전 입력 장벽·전체 viewport·focus/lease·기존 worker 예산 | [#83 대조](../verification/83-activation-recovery.md)·[ADR0108](../adr/0108-full-viewport-update-interaction.md)·[#235](../verification/235-public-launch-wiring.md), #83 CLOSED·실기기 #223 |
| FR14/16 · TS15/16/20/21/28/29/31/35 | main drain·인증 archive/원장·quarantine·원본 writer sealed 뒤 보존 정리/명시 재개 | [#208](../verification/208-online-shutdown-drain.md)·[ADR0106](../adr/0106-controlled-recovery-resume.md)·[#231](../verification/231-release-operations.md), 운영 #24/#25/#26 |

전체 FR/NFR·TS01~36 추적은 아래 표와 [19 현행 요약](19-design-evolution.md)을 함께 읽는다. 이후의 이슈별 구현 메모는 해당 단계의 이력이며, ‘후속/예정’은 현재 미구현 여부를 뜻하지 않는다. 과거 export·3판 광고 정책은 ADR0081/0091/0101로 대체됐다. 아래 M0 승인 대기·제품0줄·초기 검사 기록은 현재 상태가 아니다.

## 초기 M0 검토 결과

- 기획21개·상세설계18개·ADR9개·TS01~36 작성; 원본 화면18개 연결.
- SRP: Board truth / PlayerBoard visibility / RuleEngine transition / LieValidator proof / BotPolicy decision 책임 분리. DB·시간·전송은 포트와 어댑터로 분리.
- 규칙: 동률·타임아웃·기절 경계·중복 명령·마지막 안전칸과 공격·끊김·서버 장애 정의.
- 보안: secret online seed·Board와 public DTO 분리, STRIDE·Origin·CSRF·rate·내부 DB·백업 정의.
- 광고/i18n: 8언어와 fallback·URL/SEO, CMP 거부/철회, 자동 배치/문서 경계·플레이 광고0·script 실패 경로 정의.
- 공정성/성능/수익: **미검증 가정**과 측정 계획을 구분. 알고리즘 증명·미니 PC 성적·Google 승인은 향후 과제.
- 링크·Mermaid·스킬 검사는 초기 PR의 검증 결과를 아래에 기록한다. 제품 테스트는 아직 작성/실행하지 않았다.

## 요구사항 → 설계 → 시나리오 추적

#260 FR19~24·NFR01/02/05/06/07/08·US19~30·TS46/47/48/49/50/51/52/53/54/55 → [ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)·[설계23](23-operator-console.md)·[운영자 콘솔 PRD](../product/22-operator-console-PRD.md) → 사용자 선택(전체 운영 기능·Tailscale+패스키·3역할), 게임 상태 변경은 게임 서버 ops listener만, `ops_admin`/`ops_read` 역할 분리, 디렉터리 경계. 설계 기록이며 P1~P6 구현·실제 tailnet/Google 검수는 후속이다.

#258 FR16·NFR01/02/05/07/08·TS20/28/29/30/31/35 → [ADR0111](../adr/0111-operator-network-and-service.md)·[설계22](22-operator-service.md) → 목표 망 분리·운영자 전용 웹/API·별도 세션/DB 역할·감사·독립 배포. 제품 구현 및 실제 장비 검증은 후속이며 현재 Compose/CLI의 구현 상태와 구분한다.

#165 NFR01/05/08 · TS30 → [ADR0078](../adr/0078-yarn-workspace.md) → Yarn workspaces·immutable 설치·기존 선언 패치/빌드 허용·CI 실행 경로 → [검증165](../verification/165-yarn-workspace.md). 과거 pnpm 실행 원자료와 #83·외부 계정/운영 검수는 별도로 유지한다.

#159 FR10·NFR01/02/05/07/08 · TS18/20/26/30 → [ADR0075](../adr/0075-native-worker-restart-observation.md) → 앱 없는 native 재시작 대조·소유권 있는 bounded trace/CI 원자료 → [검증159](../verification/159-native-worker-restart-observation.md). 자연 요청자·제품 수정 #83은 미완료다.

#141 NFR01/02/04/05/07/08 · TS15/16/20/21/27/31 → [ADR0074](../adr/0074-native-preparation-build-profile.md) → 실제 공개 tail의 고정8초 생성·dev/test 코어 빌드·실제 main/PG/계측 → [검증141](../verification/141-native-preparation-build-profile.md). 과거 모든 원인의 동일성·#83·미니 PC 성능과 구분한다.

#109 CI 종료 경계 보정: NFR01/02/05/07/08·TS20/21/31/35/36 → [ADR0051](../adr/0051-fatal-runtime-shutdown.md) → actual BoardPool blocking 중 fatal 진입점 반환과 실제 PG owner-loss HTTP/WS 종료 → [검증109](../verification/109-bounded-native-daily-replay.md). 원격 관측과 deterministic 재현을 구분한다.

#82: FR14/16·NFR01/02/05/07 → 설계06/07/12·[ADR0039](../adr/0039-authenticated-personal-result-read.md) → TS15/16/20/21/31/35/36 → [검증82](../verification/82-authenticated-personal-result-read.md). 최소 결과·본인 참여·전후 철회·uniform404·90일 조회·실DB/HTTP를 확인한다.

#84 NFR05/08·TS18/26/30 → [테스트 경계](14-testing-strategy.md) → 실제 App/권한/256셀을 유지한 준비·조회 시간 관측과 단위 시나리오 분리 → [검증 기록](../verification/84-unit-arrangement-observation.md). 제품 lazy route/cold browser 계약과 테스트 상한은 유지한다.

#83/#85 FR10/NFR05/07·TS18/20/26 → [ADR0018](../adr/0018-public-offline-cache-and-safe-update.md) → production 두 탭 업데이트의 연속 observer/native lifecycle·항상 보존하는 CI trace. #74/#80의 간헐 실패는 원인 미확정이며 timeout/retry 완화 없이 분리한다. #85 진단 보존과 미완료 #83 제품 조사를 구분해 [진단 기록](../verification/85-offline-update-observation.md)을 갱신한다.

#18/#76의 FR14/NFR01/02/05/06·TS15/16/20/21/26은 [ADR0036](../adr/0036-opponent-reconnect-grace.md)의 Rust 상대 유예→공개 view/Visible 정규화→strict decode/8언어 표시로 추적한다.0은 서버 결과 대기이며 자체 판정하지 않는다. 자동 재접속·재시작 영속 복구는 후속18 출구다.

#18/#74의 FR14/NFR01/02·TS15/16/20/21은 [ADR0035](../adr/0035-reconnect-command-cursor.md)의 Rust 본인 입력 cursor→snapshot→새 controller와 새 epoch cached ACK/original revision·실제 TCP WS/HTTPS reload로 추적한다. 자동 backoff·grace 공개 상태·서버 재시작 영속 복구는 후속18 출구다.

#17/#66의 FR01/07/08/11·TS01/12/13/19/20/31~36은 [ADR0031](../adr/0031-oauth-invitation-return.md), auth HTTP/service·실제 PostgreSQL·HTTPS browser로 추적한다. 서버 거래의 canonical 초대/locale·중첩/역순·일회 소비/expiry·nickname/tutorial·저장소 거부를 검증하며 실제 온라인 화면은 다음 출구다.

#17/#52의 FR06/07·TS10/12는 [ADR0024](../adr/0024-atomic-lobby-and-online-composition.md)와 `crates/server/tests/lobby_policy.rs`의 IO 없는 경계 시험을 따른다. 실제 보드/봇·인증 전송/초대 거래·browser 출구는 후속 #17 하위 작업에서 검증한다.

#54의 FR02/06/07·TS02/10/11/12/21은 [ADR0025](../adr/0025-bounded-private-certified-board-pool.md)와 `crates/server/tests/board_pool.rs`의 실제 생성·통제된 blocking source·capacity/수명 검사로 추적한다. pool만으로 실제 대전 조립을 완료했다고 보고하지 않는다.

#16의 FR02~05/15·TS14/20/21/22는 [ADR0023](../adr/0023-authoritative-match-actor.md), `crates/protocol/tests/online.rs`, `crates/server/tests/online_state.rs`, `online_authority.rs`와 실제 PostgreSQL/WS 시험으로 추적한다. 승인된 계정 철회 observer를 actor에 연결하며 구현 중 결과를 완료 증거와 구분한다.

[#16 실행 근거](../verification/16-authoritative-match-actor.md)는 실DB23·실제TCP WS9·actor4·state11의 결과, Red→Green과 coverage gate를 기록한다. 매칭17/화면18·실제 키42·운영25/26의 출구를 완료로 표현하지 않는다.

| 요구 | 이야기 | 상세 설계 | 테스트 시나리오 / 경계 |
|---|---|---|---|
| FR01 OAuth·최소 정보 | US01 | [07 DB](07-database.md), [17 인증](17-auth-privacy.md), [18 화면](18-design-layout.md) | TS01/20/31/32/33/34/35/36 AuthService·OAuthProvider·AccountRepository |
| FR01 #44 제공자/HTTP | US01 | [ADR0020](../adr/0020-oauth-providers-and-http.md), [06 프로토콜](06-protocol.md) | TS01/20/31/32/33: 최소 authorize·signed JWT·CSRF/Origin·one-use callback·session revision·실DB |
| FR01/16 #45 권리/철회 | US01 | [ADR0021](../adr/0021-account-rights-and-apple-revocation.md), [17 인증](17-auth-privacy.md) | TS20/29/34/35: 최근 인증·명시적 연결·원자 삭제·last provider·signed notifications·실DB |
| FR01/10/11/16 #46 계정 화면 | US01/US11 | [ADR0022](../adr/0022-web-oauth-account-ui.md), [18 화면](18-design-layout.md) | TS01/19/26/31/34/35/36: 최소 요청·메모리 세션·generation·계정 권리 확인·8언어/실DB HTTP E2E |
| FR02 노게스/동일판 | US02 | [03 도메인](03-domain-model.md), [05 알고리즘](05-algorithms.md) | TS02/TS03 BoardGenerator·KnowledgeSolver |
| FR03 승패/실수 | US03 | [04 규칙](04-game-rules-spec.md) | TS04/TS05/TS14 RuleEngine·Clock |
| FR04 공격 | US04 | [04](04-game-rules-spec.md), [05](05-algorithms.md) | TS06/TS07/TS21/TS22 LieValidator·ProtocolDecoder |
| FR05 지목 | US05 | [04](04-game-rules-spec.md), [09 UX](09-screens-ux.md) | TS08/TS09 RuleEngine·InputController |
| FR06 빠른대전/봇 | US06 | [05](05-algorithms.md), [06 프로토콜](06-protocol.md) | TS10/TS11 Matchmaker·BotPolicy |
| FR07 친구방 | US07 | [06](06-protocol.md) | TS12 RoomService·AccountRepository |
| FR08 튜토리얼 | US08 | [08 client](08-client-architecture.md), [09](09-screens-ux.md) | TS13 TutorialController·StoragePort |
| FR09 데일리/공유 | US09 | [06](06-protocol.md), [07](07-database.md), [09](09-screens-ux.md) | TS17 DailyService·ReplayVerifier |
| FR10 오프라인 | US10 | [02 배포](02-deployment-network.md), [08](08-client-architecture.md) | TS18 CorePort·StoragePort·NetworkPort |
| FR11 언어/SEO | US11 | [10 i18n](10-i18n.md), [09](09-screens-ux.md), [18 화면](18-design-layout.md) | TS19/26/36 I18nPort·Router·DOM Grid |
| FR12 광고 | US12 | [11 광고](11-ads-consent.md) | TS23/TS25 AutoAdsScriptPort·NavigationPort |
| FR13 동의/정책 | US13 | [11](11-ads-consent.md), [12](12-security.md) | TS24 ConsentPort·AutoAdsScriptPort |
| FR14 재접속 | US14 | [04](04-game-rules-spec.md), [06](06-protocol.md) | TS15/TS16 MatchActor·Transport·Clock |
| FR15 튜닝 | US15 | [04](04-game-rules-spec.md), [15 구조](15-repo-structure.md) | TS27/TS30 RulesLoader·TypeGenerator |
| FR16 운영/이벤트 | US16 | [07](07-database.md), [16 운영](16-observability-ops.md), [metrics](../product/20-metrics.md), [22 운영자 서비스](22-operator-service.md) | TS20/TS28/TS29/TS30/TS31/TS35 BackupRunbook·EventRepository, 후속 운영자 인증/조회·망분리·감사 |
| NFR01 SRP/DIP | US02/US15 | [01 구조](01-architecture.md), [03](03-domain-model.md), [08](08-client-architecture.md), [15](15-repo-structure.md) | TS02/TS30 의존성·타입 경계 |
| NFR02 보안 | US01/US04 | [06](06-protocol.md), [12](12-security.md), [17](17-auth-privacy.md) | TS20/21/22/31~35 |
| NFR03 초기bundle/FPS | US11/US15 | [13 성능](13-performance.md) | TS26/TS27 build·실기기 |
| NFR04 LCP/입력/생성 | US02/US15 | [05](05-algorithms.md), [13](13-performance.md) | TS03/TS27 criterion·k6 |
| NFR05 TDD/coverage | 전체 | [14 테스트](14-testing-strategy.md) | TS01~TS36 / 각 포트 |
| NFR06 접근성 | US11 | [08](08-client-architecture.md), [09](09-screens-ux.md) | TS09/TS26 InputController·DOM Grid |
| NFR07 홈서버/복구 | US10/US16 | [02](02-deployment-network.md), [07](07-database.md), [16](16-observability-ops.md) | TS16/TS18/TS28 |
| NFR08 develop/승인 | US15 | [workflow](../workflow/git-workflow.md), [14](14-testing-strategy.md) | TS30 CI·approval record |

#163의 FR08/11·NFR01/02/05/06/08·TS13/18/19/20/26/30 → [ADR0077](../adr/0077-beginner-tutorial-basics.md) →8언어 숫자/깃발/모드 기초·단계/locale/replay 보존·규칙 화면 공유 → [검증163](../verification/163-beginner-tutorial-basics.md). 실제 초보자 이해와30초는 #27의 미완료 관찰이다.

코어 시나리오는 Clock/RNG fake로 제어하고, DB/WS는 실제 통합으로, UI/광고/언어는 DI port로 테스트한다. [백로그](../workflow/backlog.md)는 각 작업의 시나리오를 연결한다.

OAuth 기반 FR01/NFR02·TS01/20/31/32/35 → [ADR0019](../adr/0019-auth-foundation-and-delivery.md) → #43(AuthStore/CredentialVault). 이후 #44 provider/HTTP, #45 계정 권리, #46 UI를 순차 병합하고 #42 실제 계정 검수는 별도 출시 조건이다.

## 구현 기준과 남은 검증

1. **공정성:** 모든 관측 모델의 안전 진행·lie 식별 증거를 요구하고 불명확/timeout 후보는 거절. 실현 가능성은 M1 E4에서 평가하며 반례가 있으면 출시 차단.
2. **규칙:** 고정 zero 오프닝, 시작 gauge0, capacity20·새 안전칸당1, 자동 서버 target 선택, 실패 게이지 보존, chord 미제공. 경고는 공격 정보가 아닌 공통 분위기 연출.
3. **판정:** 서버 수신 순서, timeout 동률 draw, 30초 재접속 유예, 모두 끊기면 abandon draw, 서버 장애 abort.
4. **데일리:** offline replay는 검증 완료/오류 순위, server start·heartbeat가 있는 attempt만 시간 순위. 첫 검증 완료만 공식 기록.
5. **성능:** JS200KiB를 초기 critical path로 정의하고 game 청크/WASM을 별도 예산으로 측정. 전체 game JS200KiB 충족은 미확인.
6. **작업 흐름:** develop 기본, Conventional Commits, 이슈별 검토 PR, 1인 공식 review count0+필수checks+사용자 위임에 따른 에이전트 코드/diff 리뷰, 승인 전 제품 변경 CI 차단.

## 운영 전에 채워야 할 정보

미니 PC 사양/OS·회선 업로드·소비전력·별도 백업 매체·주당 시간·테스트기기·도메인·실제 운영자 연락처·미성년자 방침·Google 계정 승인·인증 CMP·8언어 검수자. 문서 작성과 승인은 가능하지만 이 값 없이 배포·법적 문구·성능 결과를 확정하지 않는다.

## 검사 기록

- `python scripts/validate_docs.py`: Markdown 66개, 기획21개·설계16개·TS30개 정의/추적·상대 링크 검사 통과.
- `node scripts/check_mermaid.mjs .tmp/docs-tools`: Mermaid 31개 실제 parser 검사, 오류0.
- system skill-creator의 `quick_validate.py`를 `python -X utf8`로 실행: 공통3개+Claude entry point3개 모두 통과.
- `git diff --check`: 통과. GitHub Actions의 docs/contribution-gate는 PR 생성 뒤 확인한다.

제품 코드는 0줄이며 제품 테스트·부하·공정성 실험은 승인 후 수행한다. Mermaid parse는 문법 검증이고 UI 시각 완성도나 제품 동작의 검증을 뜻하지 않는다.

## 초기 구현 시작과 병합 조건 이력

사용자의 OAuth 변경과 개발 시작 지시를 별도 #3 설계 PR에 기록했다. #29 초기 설정과 #3 PR은 검사 후 사용자 병합 승인을 받아 develop에 순서대로 반영한다. 그 뒤 #4 제품 작업을 시작한다. 당시의 사용자 병합 대기는 2026-10-07 순차 작업 위임으로 해소됐으며 이후에는 에이전트 리뷰·checks·최신 head 확인 후 병합한다. 설계 기록을 공정성·법적 준수·성능 입증으로 표현하지 않는다.

## OAuth·화면 변경 추적

TS31 → 최소 권한/claim·FR01/NFR02, TS32 → 거래 바인딩·NFR02, TS33 → 4개 어댑터/확장 검증·FR01/NFR01/02, TS34 → 명시적 계정 연결·FR01, TS35 → 내 정보 조회/파일 제거/삭제·FR01/16, TS36 → 무계정 연습/18개 화면·FR01/08/10/11/13. 상세 계약은 17/18 설계와 ADR0009, 구현 이슈는 #10~15/#20/#21이다.

초기 검증 기록은 PR #29의 813d13f 기준이다. 이 변경의 문서/Mermaid 결과는 #3 PR에 별도 기록한다.

#56의 FR06·TS10/11/21은 [ADR0026](../adr/0026-public-observation-online-bot-driver.md)와 `crates/server/tests/online_bot.rs`의 실제 core 봇·통제된 blocking 입력·늦은 완료/실패·public projection 검사로 추적한다.

#58의 FR02/06/07·TS02/10/11/12/21은 [ADR0027](../adr/0027-atomic-lobby-match-composition.md)와 `crates/core/tests/prepared_engine.rs`·`crates/server/tests/lobby_service.rs`의 준비/시각 시작·actual blocking 수명·취소/generation·실제 registry/core bot snapshot으로 추적한다.

#60의 FR01/02/06/07/14/16·NFR02·TS10/12/20/21/31~36은 [ADR0028](../adr/0028-session-bound-lobby-admission.md)과 authority/로비 행동·실제 PostgreSQL 철회 검사로 추적한다. 공개 HTTP/main·배정 후 최초 WS 수명·OAuth 초대/화면은 별도 후속 출구다.

#62의 FR02/06/07/14/16·NFR02·TS10/12/15/16/20/21/35는 [ADR0029](../adr/0029-initial-match-connection-lifecycle.md)의 core 시작 전 취소와 admitted actor의 첫 연결/권한 이전·지연 ingress·취소 결과/소유권 반환으로 추적한다.

#64의 FR01/02/06/07/14/16·NFR02·TS10/12/20/21/31~36은 [ADR0030](../adr/0030-authenticated-lobby-http-runtime.md)의 닫힌 Rust→TS 로비 계약·인증 HTTP/rate/세션 generation·실제 실행 조립으로 추적한다.

#66 검증에서 발견한 FR10·TS18/36의 다중 탭 업데이트 회귀는 [ADR0018](../adr/0018-public-offline-cache-and-safe-update.md)와 `tests/e2e/offline.spec.ts`의 게임 중 차단·idle 승인 뒤 실제 두 탭 reload로 추적한다. 요청 수락과 controller 변경을 분리하고 기존 lock/시간 제한을 유지한다.

#68의 FR01/06/07/14·NFR01/02/05·TS10/12/15/20/31/36은 [ADR0032](../adr/0032-session-bound-web-requests.md)의 전/후 권한 확인·메모리 fresh proof·병렬 상한/전체 deadline·취소/late reply·domain 오류 보존을 실제 AuthPort 행동 검사로 추적한다. 로비/WS 화면의 실제 HTTPS 출구는 별도 #17 후속이다.

#70의 FR01~06/10/11/14/15·NFR01/02/05/06·TS02/04~11/14~16/18~22/26/31/36은 [ADR0033](../adr/0033-online-quick-match-ui.md)의 실제 빠른 대전/공개 보드·bounded 세션 HTTP/WS·입력/결과·8언어와 Rust/PostgreSQL/HTTPS 출구로 추적한다. 친구 방 UI·자동 재접속·실제 키/하드웨어/사람 검수는 별도다.

#72의 FR01/02/06/07/08/10/11/14·NFR01/02/05/06·TS02/10/12/13/15/18~22/26/31/36은 [ADR0034](../adr/0034-friends-room-ui.md)의 명시 참가/초대 복귀·현재 방 identity/ready·seat 이동/만료·공유된 실제 온라인 화면과 Rust/SQL/HTTPS/WS 출구로 추적한다. 자동 재접속 #18은 별도다.

#78 FR01/14/NFR01/02/05 · TS15/16/20/31/35/36 → [ADR0037](../adr/0037-session-recovery-candidate.md) → AuthPort/SessionRecovery/HTTP proof 분류·브라우저 lifecycle와 실제 SQL/HTTPS 권한 차단/동일 세션 복구. WS backoff/미확인 명령은 다음18 하위 작업이다.

#80 FR14/NFR01/02/05/06 · TS15/16/20/21/26/31/36 → [ADR0038](../adr/0038-bounded-online-reconnect.md) → BoundedReconnect/OnlineController/OnlineEntry·권한 없는 후보/단조 기한/메모리 원본 명령·실제 WS/PG/HTTPS. 영속 재시작·결과 조회는 후속18이다.

#89 FR11/14/16·NFR01/02/05/06/08·TS15/16/20/21/26/31/35/36 → [ADR0040](../adr/0040-personal-result-web.md) → strict 최소 decoder/인증 HTTP/OnlineController/본인 결과 Atomic UI·actual PG/HTTPS. 선행82 병합·종료, 영속 journal/재시작 후속18.

#91 FR14·NFR05/08·TS15/16/20/26/31/35/36 → [ADR0041](../adr/0041-auth-recovery-response-observation.md) → production HTTPS 응답의 one-use 관측/전달·철회 후 UI/쓰기0/독립 proof·[검증91](../verification/91-auth-recovery-observation.md). timeout/retry와 제품 권한 변경 없음.

#93 FR11/14/16·NFR01/02/05/06/07/08·TS15/16/20/21/26/31/35/36 → [ADR0042](../adr/0042-unknown-result-details.md) → forward migration/reader/project·Rust→TS·strict decoder·8언어 최소 결과 UI·[실제 검증93](../verification/93-unknown-result-details.md). 선행91/PR92 병합·종료, 실제 journal/startup/processkill·새로고침 발견은 후속18이다.

#95 FR11/14/16·NFR05/08·TS15/16/20/21/26/31/35/36 → [ADR0043](../adr/0043-result-response-observation.md) → one-use 실제 결과 HTTP 응답 관측/동일 전달·known/unknown PC/mobile 반복·[검증95](../verification/95-result-response-observation.md). 제품/기한/SW/timeout/retry 변경 없음.

#97 FR14/16·NFR01/02/05/07/08·TS15/16/20/21/31/35/36 → [ADR0044](../adr/0044-online-storage-owner.md) → 같은 raw 연결의 session lock/write·bounded 큐/2초 deadline·owner loss ready/프로세스 종료·실제 PG/HTTP 검증 → [검증97](../verification/97-online-storage-owner.md). 기존 인스턴스를 종료한 뒤 단일 새 인스턴스로 교체하며 journal/startup abort/OS kill-restart 결과 복구는 다음 작업이다.

#99 FR14/16·NFR01/02/05/07/08·TS15/16/20/21/31/35/36 → [ADR0045](../adr/0045-result-retention-anchor.md) → 실제 저장 시각/90일 보존 anchor 분리·forward/NULL fallback·DST/정확 경계·known JSON/삭제 비복원 → [검증99](../verification/99-result-retention-anchor.md). 새 journal의 늦은 복구가 보존을 연장하지 않게 하며 실제 물리 정리25와 재시작 복구는 후속이다.

#101 FR14/16·NFR01/02/05/07/08·TS15/16/20/21/31/35/36 → [ADR0046](../adr/0046-active-match-journal.md) → typed active journal/register/discard/strict final·same-owner startup unknown abort·최소 schema/FK삭제·admitted anchor/seed 상한·실제 PG/관련 gates → [검증101](../verification/101-active-match-journal.md). 공개 admission/main 전환·OS kill-restart 통합은 후속이며 storage foundation을 사용자 복구 완료로 보고하지 않는다.


#103 FR14/16·NFR01/02/05/07/08·TS15/16/20/21/31/35/36 → [ADR0047](../adr/0047-durable-lobby-admission.md) → 실제 적용 hash/UUID·bounded async register/receipt·원래 lease/fresh authority·typed main/HTTPS·실제 OS kill/restart → [검증103](../verification/103-durable-lobby-admission.md). 새로고침 발견/상위18은 후속이다.


#105 FR01/11/14/16·NFR01/02/05/06/07/08·TS15/16/20/21/26/31/35/36 → [ADR0048](../adr/0048-latest-personal-result.md) → closed latest DTO/동일 권한·deadline/본인SQL·admitted순서/고정8언어결과화면·실제OSrestart fresh browser → [검증105](../verification/105-latest-personal-result.md). 상위18은 전체출구감사 전 OPEN이다.


#107: [ADR0049](../adr/0049-reconnect-integration-exit.md)의 관측 전용 EOF/실제 두 명 이탈·본인 결과·상위18 추적과 [검증107](../verification/107-reconnect-integration-exit.md)을 확인한다. 규칙/공개 DTO/schema 변경은 없다.


#109 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0050](../adr/0050-bounded-native-daily-replay.md) → published snapshot/전체 metadata·공유Rust 완료 evidence·strict replay/정상 거부·actual bounded worker 수명 → [검증109](../verification/109-bounded-native-daily-replay.md). 공식 첫 완료/PG/HTTP/시간신뢰/순위/UI는 후속19이며 foundation을 통합 완료로 계산하지 않는다.


#112 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0052](../adr/0052-daily-first-completion-store.md) → immutable accepted publication/worker payload binding·실제PG 첫 완료/attempt·권한/삭제·7일/90일/동시성 → [검증112](../verification/112-daily-first-completion-store.md). HTTP/timing/순위/rights export/UI는 다음 필수 하위다.


#114 FR01/09/10/16·NFR01/02/05/07·TS17/18/20/29/31/34/35/36 → [ADR0053](../adr/0053-personal-game-data-export.md) → 본인 game export bounded pages/raw·기존 auth transaction/fresh proof·삭제/만료/CPU 수명·명시 다운로드 → [검증114](../verification/114-personal-game-data-export.md). 공식 데일리 수집/timing/순위는 다음 하위다.


#116 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0054](../adr/0054-authenticated-daily-submission-http.md) → closed 인증 Daily definition/submit/own·accepted snapshot/공유 bounded CPU·첫 완료/Practice·현재 세션 응답 장벽 → [검증116](../verification/116-authenticated-daily-http.md). trust는 verified_completion이며 ticket/heartbeat/순위/명시 UI는 후속19다.


#118 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0055](../adr/0055-bounded-daily-time-authority.md) → pure time policy/bounded authority·actual native evidence/45초/TTL/immutable retry·철회/재시작 → [검증118](../verification/118-daily-time-authority.md). 이 단계는 공개 수집·DB·HTTP·UI를 활성화하지 않으며 후속 rights export 확장 뒤 순차 연결한다.


#120 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0056](../adr/0056-daily-time-persistence-and-export.md) → rights-first nullable time/실PG sealed first completion·불변/본인export → [검증120](../verification/120-daily-time-persistence-and-export.md). 공개 시간HTTP·두 순위/UI·상위19는 후속이다.


#122 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0057](../adr/0057-authenticated-daily-timing-http.md) → 인증 start/heartbeat/submit-timed·same authority/reap/current proof/실PG → [검증122](../verification/122-authenticated-daily-timing-http.md). 순위/UI/상위19는 후속이다.


#124 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0058](../adr/0058-public-daily-rankings.md) → public bounded 두 순위/accepted metadata·현재 nickname·secret 제외·실PG snapshot/index·[검증124](../verification/124-public-daily-rankings.md). 명시 공식 웹/대기/상위19 통합은 후속이다.


#126 FR09/10·NFR01/02/05/07/08·TS17/18/21/31/35/36 → [ADR0059](../adr/0059-accepted-daily-core-initialization.md) → accepted snapshot Native/WASM/worker·Rust 단일 규칙·strict16KiB/no fallback·golden parity → [검증126](../verification/126-accepted-daily-core-initialization.md). 공식 웹/대기·상위19 통합은 후속이다.


#128 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/29/31/35/36 → [ADR0060](../adr/0060-daily-client-and-explicit-pending.md): strict generated daily client·메모리 revision/전후 proof·공개 무쿠키 순위·설정의 현재 계정 명시 제출/terminal post-proof·pending만 제거. 실제 검증은 [검증128](../verification/128-daily-client-and-explicit-pending.md). 공식 시작/controller·순위 화면/상위19는 후속이다.


#130 FR09/10/11·NFR01/02/05/06/08·TS17/18/19/20/21/26/36 → [ADR0061](../adr/0061-daily-rankings-ui.md) → 공개 두 순위 lazy 화면/무쿠키·UTC 새로고침·역순/취소/offline·미발행/빈/실패 구분·8언어 semantic table/긴 nickname → [검증130](../verification/130-daily-rankings-ui.md). 공식 시작/controller·본인 receipt/공유·상위19는 후속이다.


#132 FR01/09/10/11/16·NFR01/02/05/06/07/08·TS17/18/19/20/21/22/26/29/31/35/36 → [ADR0062](../adr/0062-official-daily-flow.md) → 명시 공식 시작/accepted WASM·단일 heartbeat/owner 수명·unverified 후보 선보존/같은 attempt 재시도·본인 receipt/두 시간 신뢰·allowlist 공유/8언어 → [검증132](../verification/132-official-daily-flow.md). 실제 OAuth/운영/사람 검증과 상위19 전체 출구는 별도다.


#134 FR16·NFR01/02/05/07/08·TS20/21/22/24/29/31/34/35/36 → [ADR0063](../adr/0063-event-domain-contracts.md) → closed client/server 권위·목적별 consent/identity·30일/달력13개월·bounded NSM/D7/완결성·domain95 누락 방지 → [검증134](../verification/134-event-domain-contracts.md). 실제 PG 수집/retention·권리/운영·상위20은 후속이다.


#136 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0064](../adr/0064-essential-event-store-and-rights.md) → committed PG source/동일account 잠금·불변 dedup/원래30일·default-deny optional·본인 typed event export/삭제 → [검증136](../verification/136-essential-event-store-and-rights.md). 자동 수집/물리retention/집계·상위20은 후속이다.

#138 FR01/09/14/16·NFR01/02/05/07/08·TS15/16/17/18/20/21/29/31/35/36 → [ADR0065](../adr/0065-atomic-essential-event-producers.md) → 원본 transaction 안의 자동 essential 수집·UUID순 계정 잠금·공동 rollback·재전송 비복원·unknown OS 복구/본인 HTTPS 다운로드 → [검증138](../verification/138-atomic-essential-event-producers.md). 물리 보존·first-normal/NSM/D7·상위20 통합 출구는 후속이다.

#140 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/35 → [ADR0066](../adr/0066-bounded-raw-event-retention.md) → 원래 occurred_at30일 물리 삭제·500개/transaction·2초/SKIP LOCKED·최소 row-lock 권한·main 별도 maintenance → [검증140](../verification/140-bounded-raw-event-retention.md). calendar13개월/first-normal/NSM·D7와상위20은후속이다.


#143 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0067](../adr/0067-authoritative-metric-snapshots.md) → collection/30일 경계·RR/2초/10000입력·권위 first-normal 근거·NSM/D7 불완전 거절 → [검증143](../verification/143-authoritative-metric-snapshots.md). 새 개인 first marker/평생flag 없이 기존 source90일을 사용하며 익명 저장/13개월/운영조회·상위20 감사는 후속이다.


#145 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0068](../adr/0068-anonymous-metrics-retention-and-operations.md) → same-RR 익명 scalar 집계·원래13달력개월/500개2초 정리·자동주기/로컬운영·계정삭제·상위20 감사 → [검증145](../verification/145-anonymous-metrics-retention-and-operations.md). optional21/외부42·25/26·27·미확정83/141은 별도다.


#148 NFR01/02/05/07/08 · TS15/16/20/21/31 → [ADR0069](../adr/0069-main-preparation-diagnostics.md) → 실제 child별 고유 로그·단조 단계/실패 상태·재시작 보존 → [검증148](../verification/148-main-preparation-diagnostics.md). 상위141의 미확정 준비 원인과 진단 보존을 구분한다.


#150 FR01/10/11/13·NFR01/02/06/07/08·TS18/19/24/26/31/35/36 → [ADR0070](../adr/0070-technical-storage-notice.md) → 읽기 전용8언어 실제 저장소/쿠키·footer/route/dialog·유지/삭제/메모리 대체 → [검증150](../verification/150-technical-storage-notice.md). 실제 CMP/전체 정책/외부147·상위21과83/141은 별도다.


#152 FR11/13·NFR01/02/06/07/08·TS19/24/26/29/31/36 → [ADR0071](../adr/0071-purpose-consent-port.md) → 목적별 닫힌 current CMP port/재열기수명·8언어설정·실행앱미설정차단 → [검증152](../verification/152-purpose-consent-port.md). 실제CMP/계정탭/서버동의·선택수집/외부147·상위21은후속이다.


#154 FR10·NFR01/02/05/07/08·TS18/20/26 → [ADR0072](../adr/0072-offline-fetch-diagnostics.md) → fixture 전용 respondWith/handled 독립 수명·원본 Promise/stream/반환/예외 보존·닫힌 진단 → [검증154](../verification/154-offline-fetch-diagnostics.md). 제품 원인 #83은 별도 OPEN이다.


#156 FR01/10/11/13·NFR01/02/05/06/07/08·TS18/19/20/24/26/29/31/35/36 → [ADR0073](../adr/0073-consent-context-and-expiry.md) → 메모리 현재 context/revision/만료·계정탭/복원 취소·시계/타이머 정리 → [검증156](../verification/156-consent-context-and-expiry.md). 실제 CMP/서버 proof/선택 수집·외부147/상위21은 후속이다.

#161 FR10·NFR01/02/05/07/08·TS18/20/26/30 → [ADR0076](../adr/0076-pointer-warmup-reproduction.md) → heap 없는 fetch/anchor·제한된 일반 입력/control·실제 old재시작/native 목적·원래10초 관측 → [검증161](../verification/161-pointer-warmup-reproduction.md). 제품 수정 #83과 외부147/42는 후속이다.


#167 FR08/11·NFR01/02/05/06/08·TS13/18/19/20/26/30 → [ADR0079](../adr/0079-action-first-tutorial.md) → 현재 과제/버튼 우선·공개 expected 좌표 강조·한국어/8언어 위치 안내 → [검증167](../verification/167-action-first-tutorial.md). 실제 사람의 이해·30초 성취는 #27에서 확인한다.


#174 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0080](../adr/0080-session-consent-authority.md) → 서버 검증 port/현재 세션·서버 revision CAS/목적별 철회·원자 권한/2초·실PG/삭제 cascade → [검증174](../verification/174-session-consent-authority.md). 현재 동의 조회는177/178에서 연결하며 파일 제공은 제거한다. 실제 CMP/선택 이벤트 저장·상위21과83은 별도 미완료다.


#176 설계 변경 · FR01/09/11/13/16 · NFR01/02/05/06/08 · TS17~22/24/26/29/34~36 → [ADR0081](../adr/0081-my-info-and-export-removal.md) → [설계 검토176](../verification/176-my-info-design.md) → #177 조회 API→#178 내 정보/파일 다운로드 제거. 현재 코드의 제거 완료는 #178에서 검증한다.


#177 FR01/09/11/13/16·NFR01/02/05/07/08·TS17/19/20/21/22/24/29/34/35/36 → [ADR0082](../adr/0082-self-only-me-read-api.md) → 본인overview/history·90일/전체요약/20개·현재동의view·권한/철회/2초/실PG → [검증177](../verification/177-my-info-read-api.md). 화면과파일제거는178이다.


#178 FR01/09/11/13/16 · NFR01/02/05/06/07/08 · TS17~22/24/26/29/34~36 → [ADR0083](../adr/0083-my-info-client-and-export-removal.md) → 내 정보4화면·공통 기기 설정·game/self 인증 scope·메모리/취소·파일 UI/DTO/3 API 제거 → [검증178](../verification/178-my-info-pages.md).


#182 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0084](../adr/0084-bounded-consent-control-http.md) → 현재 cookie 세션의 동의 조회/서버 CAS 재검증·목적별/전체 철회 HTTP·기본 verifier 차단 → [검증182](../verification/182-consent-control-http.md). 선택 이벤트 at-write·실제 CMP/외부147·상위21은 후속이다.


#184 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0085](../adr/0085-atomic-optional-event-storage.md) → 현재 세션/목적/revision의 같은 transaction 저장·별도 탭 상관키·불변 재시도·선택 raw30일/보존 → [검증184](../verification/184-optional-event-storage.md). 실제 CMP/공개 collector·외부147·상위21은 후속이다.


#186 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0086](../adr/0086-consent-operation-deadline.md) → 동의 HTTP/전후세션/검증IO/두transaction의 동일 deadline·실제 backend 종료·공통 PG 기한 → [검증186](../verification/186-consent-operation-deadline.md). 실제 CMP/수집기·상위21/외부147·83은 후속이다.


#188 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0087](../adr/0087-optional-event-http.md) → 폐쇄 단건/최소receipt·현재세션/같은transaction동의·원래기한/실제backend·실HTTPS → [검증188](../verification/188-optional-event-http.md). 실제CMP/브라우저자동수집·외부147·상위21/83은 후속이다.


#190 FR01/11/13/16·NFR01/02/05/06/07/08·TS19/20/21/22/24/26/29/31/35/36 → [ADR0088](../adr/0088-consent-and-event-client.md) → 현재self동의제어/화면·현재목적교집합/직전서버확인·단건취소/landing·Rust목적원천 → [검증190](../verification/190-consent-and-event-client.md). 실제CMP/광고·외부147/42·상위21/83은 후속이다.


#192 FR10/11·NFR01/02/05/06/07/08·TS18/19/20/26/30/31 → [ADR0089](../adr/0089-error-document-pages.md) → 명시403/404·고정locale복귀/검색제외·공통문서분류/dev-preview실HTTP → [검증192](../verification/192-error-pages.md). 운영origin24·admin/외부147/42·상위21/83은 후속이다.


#194 FR12/13·NFR01/02/05/07/08·TS23/24/25 → [ADR0090](../adr/0090-ad-request-policy.md) → Rust 화면/빈도·양쪽 제한/예약 계획·폐쇄 JSON/생성 TS·native/WASM → [검증194](../verification/194-ad-request-policy.md). 실제 잠금/저장·화면/SDK·상위22/21/147은 후속이다.


#196 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 사용자 자동광고 승인·3판/H5 대체·script port/공개문서/현재목적/게임 새문서 경계 → [검증196](../verification/196-auto-ads-design.md). 제품 구현과 실제 CMP/운영147·상위22/21은 후속이다.


#199 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 자동광고 script port/현재권한·공개/보호문서 경계·기본0/실제root·194미사용제거 → [검증199](../verification/199-auto-ads-runtime.md). 실제 CMP/Google운영147·상위22/21·83/198은 별도다.


#198 FR01/16·NFR01/02/05/08·TS20/29/34/35 → [ADR0092](../adr/0092-auth-bootstrap-cookie-ownership.md) → bootstrap의세션cookie쓰기분리/실제cookieCSRF·이전조회/재인증경합·새문서/명시삭제 → [검증198](../verification/198-auth-bootstrap-cookie-ownership.md). 원격단일원인/실제제공자42·83과구분한다.


#202 FR11/13·NFR01/02/05/06/08·TS18/19/20/26/30/31 → [ADR0093](../adr/0093-public-locale-documents.md) → 공개24HTML/설정origin·canonical/hreflang/sitemap·private noindex/SPA head → [검증202](../verification/202-public-locale-seo.md). 실제도메인/정책/번역 최종검수·상위23/147/24와83은 별도다.


#204 FR08/11/12/13·NFR01/02/05/06/08·TS13/18/19/20/23/26/30/31 → [ADR0094](../adr/0094-tutorial-guide-document.md) → 공개learn/학습쓰기0·명시고정locale시작/게임분리·32HTML/광고0 → [검증204](../verification/204-tutorial-guide-document.md). 실제색인/정책/전문번역·사람검수/83은별도다.


#206 FR16·NFR01/02/05/07/08·TS20/21/28/31/35/36 → [ADR0095](../adr/0095-normal-shutdown-signals.md) → UnixSIGTERM/SIGINT 정상종료·private factory/child검증·fatal불변 → [검증206](../verification/206-normal-shutdown-signals.md). 활성게임drain/실제Docker·호스트24/83은별도다.


#208 FR03/06/07/14/16·NFR01/02/05/07/08·TS15/16/20/21/28/31/35/36 → [ADR0096](../adr/0096-online-shutdown-drain.md) → 정상신호 후 새매칭 차단·기존 판/재접속/저장 drain·ready503·bounded 실패종료 → [검증208](../verification/208-online-shutdown-drain.md). 실제Docker/호스트24·백업25/성능26/83은별도다.


#211 FR01/10/11/14/16·NFR01/02/05/07/08·TS15/16/18/19/20/21/26/28/31/35/36 → [ADR0097](../adr/0097-isolated-container-deployment.md) → locked source 이미지·파일secret/nonroot·공개포트0·nginx32locale/오류·API/WS·정상stop → [검증211](../verification/211-isolated-container-deployment.md). 실제계정/호스트24·백업25/성능26/83은별도다.

#219 FR01/09/10/11/16·NFR01/02/03/05/06/07/08·TS17/18/19/20/24/26/30/36 → [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md): 웹내 전적/설정/랭킹·PNG 다운로드 제거, 선택적 PWA manifest/아이콘·8언어 user-gesture 설치·메뉴 안내/실행 상태·같은 SW/권한 경계. 설계 병합 뒤 제품 구현, 실제 OS 설치/외부 origin과 #83은 별도다.

#221 FR01/09/10/11/16·NFR01/02/03/05/06/07/08·TS17/18/19/20/24/26/30/36 → [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md) → InstallPort/8언어 설정·one-shot gesture/상태·manifest/PNG/maskable/Apple·동일origin 정적 제공·사용자 PNG다운로드 제거/웹 공유 → [검증221](../verification/221-installable-pwa.md). 실제 OS 설치/외부 origin·OAuth와 #83은 별도다.

2026-11-10 #83 FR10·TS18/20/26/30 → [ADR0102](../adr/0102-update-interaction-barrier.md) → 실제 입력 겹침4/8fail의 native Warm Up/Restart origin짝·prepare ACK 전 modal 입력 잠금·NACK/lease/focus·24+64retry0 검증 → [검증83](../verification/83-activation-recovery.md). 과거 진단은 이력이며 Chromium 자체/실기기223 검수는 별도다.

#231 FR16/NFR03~05/07 배포 운영 완성: [ADR0106](../adr/0106-controlled-recovery-resume.md)·[OPS231 인수](../verification/231-release-operations.md). 원본을 차단한 뒤만 복구 재개하며 과거 checkpoint만으로 재개하지 않는다. 실제 main/WS 부하·초기/lazy/WASM 보고와 운영 설정 점검을 준비하고, 계정/장비/매체/실기기 확인은 별도로 남긴다.

#233 FR12/13·TS20/21/23/24/25/30/35/36: 사용자GoogleCMP공식방식명시승인→[ADR0107](../adr/0107-google-cmp-bootstrap.md). 동의 전 공개 태그는광고요청pause이며기존Google쿠키읽기가능성을고지했다. 미설정/거부광고0·개인/게임/인증문서격리는유지한다. 실제연결/운영은후속.

#235 FR11/12/13/16·TS18/19/20/21/23/24/25/26/29/30/31/35/36: [ADR0108](../adr/0108-full-viewport-update-interaction.md)·[ADR0109](../adr/0109-current-session-google-consent-evidence.md)·[검증235](../verification/235-public-launch-wiring.md). 현재 사용자 TCF 제출은 Google 서명 인증이 아니다. 목적별 자체 통계/Google 광고 교집합·원문 미저장·현재 세션/CAS/철회와 태그 준비 직후부터 문서 격리를 검토한다. 법적 문구가 없는 문서는 미게시이며 Google모드 빌드를 허용하지 않는다.

#237 FR11·TS18/19/20/26/30/36: 사용자가 승인한 [표시명 Liar Minesweeper](../product/14-naming.md)를 웹/PWA/공유/현재 문서에 반영한다. 기존 설치·저장·운영 식별자와 보존 원문은 유지하며 [NAME237-01~04](../verification/237-liar-minesweeper-name.md)를 검증한다.
