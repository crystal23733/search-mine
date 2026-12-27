# 19. 테스트 시나리오

> 2026-11-10 [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md): 웹내 조회/관리와 선택적 PWA 설치가 현행 요구이며 남은 PNG 저장은 #221에서 제거한다. 과거 text/PNG 실행 기록은 이력으로 보존한다.
> 2026-11-01 최신 변경: [ADR0081](../adr/0081-my-info-and-export-removal.md)의 내 정보/파일 다운로드 제거가 현행 목표다. 아래 #114 등 과거 export 실행 기록은 당시 구현 이력이며 새 다운로드 기능의 요구가 아니다.

TS18/20/26/30 확장(#159): 앱 없는 두 탭의 첫 제어권 준비 후 동일workerURL bytes를 갱신한다. control과 stopping 직후 재시작 요청/실제old재시작/원래10초reload를 구분한다. Browser trace의 다른 소유자 보호·동기/누락 완료·상한/중복 정리를 확인하고 자연 E2E의 최초 실패·native 자료를 CI에 보존한다. [ADR0075](../adr/0075-native-worker-restart-observation.md). #83 제품 수정 완료를 주장하지 않는다.

TS18/20 진단 확장(#159): 실제 Linux 최초 CI의 빈 trace를 성공 자료로 세지 않는다. 진단 종료에만5초 상한을 두고 End의 미응답/거절과 완료 event 누락을 닫힌 단계로 구분한다. 원래 load10초·제품 예산·재시도·network manager는 유지한다.

TS21/27 확장(#141): 공개 tail seed5108을 실제 생성·인증하고 기존 main 캐시 준비8초 안에 완료한다. dev/test 빌드에서 코어만 opt1이며 debug assertion/overflow·RNG/규칙/실제 OsSeedSource를 유지한다. 실제 PG·native main 재시작/취소·계측을 확인하고 단위 준비 예산과 미니 PC 목표를 구분한다. [ADR0074](../adr/0074-native-preparation-build-profile.md).

> 적용: pm-execution:test-scenarios · 입력: [Stories](17-stories.md), [PRD](16-PRD.md)
> 설계 단계 시나리오이며 테스트 코드를 실행했다는 뜻이 아니다. 각 항목은 목적·전제·역할·행동·예상 결과·경계를 함께 정의한다.

## TS01: OAuth 시작·닉네임·삭제 (US01)

- 목적: 기존 계정으로 최소 정보만 제공해 서비스 계정을 만들고 삭제한다.
- 전제·역할: fake provider/Clock/Repository, 최초 방문자.
- 단계와 각 결과: 4개 제공자 중 하나로 인증 → 검증된 식별자만 매핑; 닉네임 → 계정 완성/세션 회전; 삭제 → 세션 철회·신원/순위 식별자 제거; 이전 쿠키 → 거절.
- 최종 기대·예외: 비밀번호 입력/API/컬럼 없음; 이메일/실명/사진 미보관; 1/2/16/17 grapheme·NFC 경계; 취소 시 원래 화면 복귀.
- 테스트 경계·계층: AuthService / OAuthProvider / AccountRepository / 통합+E2E.

## TS02: 동일 판·비밀 미전송 (US02)

- 목적: 동일 판·비밀 미전송의 관찰 가능한 행동을 보장한다.
- 전제·역할: 고정 seed/버전/오프닝, 두 플레이어.
- 단계와 각 결과: native와 WASM local fixture를 생성한다 → 같은 판; online snapshot을 받는다 → 공개 필드만.
- 최종 기대·예외: 지뢰/seed/상대 셀/lie truth가 JSON·DOM·cache·로그에 없음.
- 테스트 경계·계층: BoardGenerator / SnapshotProjection / 속성+통합.

## TS03: 노게스 증명 (US02)

- 목적: 노게스 증명의 관찰 가능한 행동을 보장한다.
- 전제·역할: 작은 판 전수 집합·256셀 seed corpus, solver.
- 단계와 각 결과: 안전 추론을 반복한다 → 증명된 칸만; 완료한다 → safeTotal 일치; 막힌 판을 생성기에 준다 → 거절.
- 최종 기대·예외: solver가 정답을 읽지 않고 논리 증거를 내며 timeout은 채택 안 됨.
- 테스트 경계·계층: KnowledgeSolver / BoardGenerator / 단위+proptest.

## TS04: 열기·flood·flag (US03)

- 목적: 열기·flood·flag의 관찰 가능한 행동을 보장한다.
- 전제·역할: zero 영역·flag·mine fixture, 플레이어.
- 단계와 각 결과: flood를 연다 → 새 안전칸 증가; 같은 cell 재전송 → 증가 없음; flag 셀 open → 거절.
- 최종 기대·예외: 초기 opening gauge0, 후속 새 셀당1, mine은 진행률0.
- 테스트 경계·계층: RuleEngine / PlayerBoard / 단위.

## TS05: 기절 경계 (US03)

- 목적: 기절 경계의 관찰 가능한 행동을 보장한다.
- 전제·역할: fake tick=0, mine 셀, 플레이어.
- 단계와 각 결과: mine을 연다 → stun3000; tick2999 입력 → 거절; tick3000 입력 → 허용.
- 최종 기대·예외: 중첩 stun은 max deadline, 연결 동기화는 허용.
- 테스트 경계·계층: RuleEngine / Clock / 단위.

## TS06: 공격 후보·게이지 (US04)

- 목적: 공격 후보·게이지의 관찰 가능한 행동을 보장한다.
- 전제·역할: gauge20, truth1/8/0·공개 셀·기존 overlay fixture.
- 단계와 각 결과: attack한다 → 닫힌 비제로±1만; 최대2나 후보없음 → 실패; 공개 상태를 조사한다 → 위치 숨김.
- 최종 기대·예외: 1→2/8→7, 실패는 gauge 보존, 성공0, 셀 중복 없음.
- 테스트 경계·계층: LieValidator / RuleEngine / 단위+속성.

## TS07: 간파 증명·두 lie (US04)

- 목적: 간파 증명·두 lie의 관찰 가능한 행동을 보장한다.
- 전제·역할: 관측은 같지만 진실 다른 작은 판 모델, 검증자.
- 단계와 각 결과: 모든 모델의 안전 행동을 찾는다 → 증거; 특정 모델만 가능한 경로 → 거절; 두 lie 조합 → 함께 검증.
- 최종 기대·예외: 한 경로 정답 참조·모호한 lie 식별·budget 초과는 적용 불가.
- 테스트 경계·계층: LieValidator / KnowledgeSolver / 전수+proptest.

## TS08: 정확한 지목·반사 (US05)

- 목적: 정확한 지목·반사의 관찰 가능한 행동을 보장한다.
- 전제·역할: 공개 lie, attacker gauge>0, fake clock.
- 단계와 각 결과: defender가 accuse한다 → truth 복원; attacker 상태 확인 → 2초 stun·gauge0; command 재전송 → 1회 효과.
- 최종 기대·예외: 본인 성공 지목은 기절 없음, active overlay 제거.
- 테스트 경계·계층: RuleEngine / Clock / 단위.

## TS09: 오지목·입력 모드 (US05)

- 목적: 오지목·입력 모드의 관찰 가능한 행동을 보장한다.
- 전제·역할: 참 숫자·닫힌 셀·0 fixture, 키보드/터치 사용자.
- 단계와 각 결과: 참 숫자를 지목 → 본인3초; 닫힌/0 지목 → invalid; long press 후 click → 1명령.
- 최종 기대·예외: 우클릭 메뉴·A 모드·touch 모두 같은 intent.
- 테스트 경계·계층: RuleEngine / InputController / 단위+E2E.

## TS10: 10초 봇 백필 레이스 (US06)

- 목적: 10초 봇 백필 레이스의 관찰 가능한 행동을 보장한다.
- 전제·역할: fake clock 9999/10000, 대기자2·매칭자.
- 단계와 각 결과: 기한 전 human 예약 → human 한 번; 기한의 예약 → bot 또는 다음 큐; cancel → 시작 없음.
- 최종 기대·예외: 한 queue에 match_id 하나, 봇 표시와 난이도3.
- 테스트 경계·계층: Matchmaker / Clock / 통합.

## TS11: 봇 정보 제한 (US06)

- 목적: 봇 정보 제한의 관찰 가능한 행동을 보장한다.
- 전제·역할: 같은 PublicView·다른 hidden Board fixture, BotPolicy.
- 단계와 각 결과: 같은 view로 choose → 동일 의도; 난이도 변경 → 간격 변화; 막힌 판 → 확정 지목/대기.
- 최종 기대·예외: 봇에 Board 참조 없음, 숨은 정답 차이가 입력에 영향 없음.
- 테스트 경계·계층: BotPolicy / CorePort / 단위+속성.

## TS12: 친구 방 (US07)

- 목적: 친구 방의 관찰 가능한 행동을 보장한다.
- 전제·역할: host/friend/third account, 만료 clock.
- 단계와 각 결과: create→code/link; friend join→2seat; third join→full; 만료 후 join→expired.
- 최종 기대·예외: room code가 player session을 대체하지 않음, 중복 탭·ready 경계.
- 테스트 경계·계층: RoomService / AccountRepository / 통합+E2E.

## TS13: 튜토리얼 (US08)

- 목적: 튜토리얼의 관찰 가능한 행동을 보장한다.
- 전제·역할: 첫 방문·저장소 사용 불가 fixture, 초보자.
- 단계와 각 결과: 접속→tutorial; attack1회→안내; accuse1회→반사; skip/replay→홈/재학습.
- 최종 기대·예외: 30초 이해는 수동 E1 관찰, 초대 링크 유지, 광고0.
- 테스트 경계·계층: TutorialController / StoragePort / E2E+수동.

TS13/18/19/20/26 확장(#163): 첫 단계의 숫자/대각선/깃발/모드 기초를8언어로 읽고 native summary를 접거나 다시 펼친다. 설명만 읽어서는 학습 단계/게이지/완료/skip/초대가 바뀌지 않는다. 첫 실제 동작 뒤 자동으로 접히며 이후 재열기와 언어 변경은 현재 진행을 유지한다. replay는 새 학습과 기초를 다시 보여 주며 규칙 화면에도 같은 안내가 있다. 실제 WASM 공격/지목/반사·저장소 거부/무계정/광고0·360px/keyboard를 확인하고 사람의 이해는 #27과 구분한다.

TS26 추가(#163):360px의8언어 보드 모드/도움말 버튼은 글자 전체가 한 줄로 버튼 안에 표시되고44px 이상 제어 영역을 유지한다. 문자가 잘리거나 한 글자씩 줄바꿈되지 않도록 실제 텍스트 영역을 측정하며 버튼의 줄 이동은 허용한다.

## TS14: 종료·무승부·동시 입력 (US03)

- 목적: 종료·무승부·동시 입력의 관찰 가능한 행동을 보장한다.
- 전제·역할: same ingress tick, seat0/1, 마지막 safe 셀, deadline.
- 단계와 각 결과: 입력을 직렬 적용 → 먼저 commit 완료 승리; 종료 후 attack→거절; deadline 동률진행→draw.
- 최종 기대·예외: 승패1회, timeout 이후 입력 무효, 규정 순서 fixture 재현.
- 테스트 경계·계층: MatchActor / RuleEngine / Clock / 단위+통합.

## TS15: 재접속·중복 (US14)

- 목적: 재접속·중복의 관찰 가능한 행동을 보장한다.
- 전제·역할: revision gap, 끊긴 player, fake clock.
- 단계와 각 결과: resume→권위 snapshot; old command retry→cached ack; grace30초 초과→forfeit.
- 최종 기대·예외: server time 계속 흐름, old epoch 거절, flag/gauge 중복 없음.
- 테스트 경계·계층: MatchActor / Transport / Clock / WS통합+E2E.

## TS16: 서버 장애·두 명 끊김 (US14)

- 목적: 서버 장애·두 명 끊김의 관찰 가능한 행동을 보장한다.
- 전제·역할: 진행중 매치·pending 저장, 운영자.
- 단계와 각 결과: 둘 모두 grace 만료→abandon draw; 서버 재시작→abort; 복구→결과 저장1회.
- 최종 기대·예외: abort 승패/광고 카운트 제외, 로컬 권위 전환 금지.
- 테스트 경계·계층: MatchRecovery / MatchRepository / 통합.

## TS17: UTC 데일리·순위 (US09)

- 목적: UTC 데일리·순위의 관찰 가능한 행동을 보장한다.
- 전제·역할: UTC 전후 날짜·공개 seed version, 제출자.
- 단계와 각 결과: 동일 date 로드→동일 판; 유효 replay 제출→첫 완료; duplicate attempt→같은 결과.
- 최종 기대·예외: 동시 제출 unique, modified log 거절, online/offline timing 구분.
- 테스트 경계·계층: DailyService / ReplayVerifier / 통합+E2E.

## TS18: 오프라인 캐시·제출 (US10)

- 목적: 오프라인 캐시·제출의 관찰 가능한 행동을 보장한다.
- 전제·역할: 캐시 있음/없음·IndexedDB 실패, 솔로.
- 단계와 각 결과: network off→local 표시; daily complete→대기저장; 복구→제출; 만료 verifier→개인 기록.
- 최종 기대·예외: 미캐시 최초 접속 무보장, 중복 제출 없음, 비밀·광고 캐시 없음.
- 테스트 경계·계층: CorePort / StoragePort / NetworkPort / E2E.

## TS19: 8언어·URL·폴백 (US11)

- 목적: 8언어·URL·폴백의 관찰 가능한 행동을 보장한다.
- 전제·역할: 8locale·누락 키·browser ja-JP/zh-Hant, 방문자.
- 단계와 각 결과: localized URL→우선; 언어변경→URL/설정 갱신; 누락→en; unsupported→en.
- 최종 기대·예외: match 유지, canonical/hreflang/x-default, placeholder/복수형 일치.
- 테스트 경계·계층: I18nPort / Router / 단위+E2E.

## TS20: 인증·CSRF·Origin (US01)

- 목적: 인증·CSRF·Origin의 관찰 가능한 행동을 보장한다.
- 전제·역할: 외부 origin·expired cookie·old epoch·XSS nickname, 공격자.
- 단계와 각 결과: WS handshake/HTTP write→거절; nickname 렌더→문자 escape; DB 문자열→바인딩.
- 최종 기대·예외: 세션 원문 미로그, DML 권한으로 schema 변경 불가.
- 테스트 경계·계층: AuthAdapter / SqlxRepository / 통합.

## TS21: 입력 폭주·검증 (US04)

- 목적: 입력 폭주·검증의 관찰 가능한 행동을 보장한다.
- 전제·역할: 8KiB 초과·negative cell·unknown v·20/s 초과, 공격자.
- 단계와 각 결과: 각 invalid frame 전송→안정 error/close; 생성폭주→bounded reject.
- 최종 기대·예외: CPU/메모리 무제한 증가 없음, 다른 매치 진행 유지.
- 테스트 경계·계층: ProtocolDecoder / RateLimiter / 통합+k6.

## TS22: 모든 공개 경로의 비밀 (US04)

- 목적: 모든 공개 경로의 비밀의 관찰 가능한 행동을 보장한다.
- 전제·역할: active lie·상대 공개 정보·secret seed fixture, 사용자.
- 단계와 각 결과: snapshot/delta/error/aria/cache/log 수집→공개 DTO만.
- 최종 기대·예외: lie boolean·truth·source·상대 cells·online seed 없음.
- 테스트 경계·계층: SnapshotProjection / BoardRenderer / 통합+E2E.

## TS23: 자동 광고 script 경계 (US12)

- 목적: AdSense 자동 배치의 교체 가능한 연결과 기본 차단을 보장한다.
- 전제·역할: fake AutoAdsScriptPort·현재 CMP·8locale의 공개/보호 문서, 사용자.
- 단계와 각 결과: 미설정/미동의/오프라인→script0; valid 목적의 홈/규칙→문서당1회; 재통지→중복0; load 실패/timeout→게임/탐색 계속.
- 최종 기대·예외: query/hash/개인/인증/오류/게임 문서·첫방문 tutorial 전환에서 script0. 자체3판 카운터/H5 전면은 기본 범위에서 제외한다. script load를 impression으로 집계하지 않는다.
- 테스트 경계·계층: AutoAdsScriptPort / ConsentPort / NavigationPort / 단위+실브라우저, 실제 Google 설정147.

## TS24: CMP 거부·실패·철회 (US13)

- 목적: CMP 거부·실패·철회의 관찰 가능한 행동을 보장한다.
- 전제·역할: fake CMP valid/denied/unknown/error, 사용자.
- 단계와 각 결과: 거부→게임 시작; 실패→광고0; 동의→safe screen SDK1회; 철회→추가요청0.
- 최종 기대·예외: 분석 purpose 별도, 정책/저장소 고지·재열기, 실제 인증 CMP 별도 수동 검수.
- 테스트 경계·계층: ConsentPort / AutoAdsScriptPort / E2E+수동.

## TS25: 플레이 중 광고 금지 (US12)

- 목적: SDK가 시작된 문서와 실제 게임 문서를 분리한다.
- 전제·역할: 허용 공개 문서·script loading/loaded/failed·현재 동의/계정/온라인, 지연된 callback.
- 단계와 각 결과: 보호 화면 이동→router publish/게임 시작 전 새 문서 navigation; popstate/BFCache→재검사; 철회/만료/오프라인/owner 변경→취소·현재 문서 reload; 광고 없는 문서→기존 SPA 유지.
- 최종 기대·예외: script 노드 제거만으로 unload를 주장하지 않는다. 실제 새 game 문서는 script0·로딩 실패가 게임 대기가 되지 않음·guard 실패 시 안전 화면 유지. 운영 overlay/vignette 차단·page exclusions는147에서 실검수한다.
- 테스트 경계·계층: AutoAds lifecycle / NavigationPort / 실제 브라우저 document 경계+운영 검수.

## TS26: 접근성·작은 화면 (US11)

- 목적: 접근성·작은 화면의 관찰 가능한 행동을 보장한다.
- 전제·역할: 360px·키보드·screen reader·reduced-motion, 사용자.
- 단계와 각 결과: 모드 변경→열기/깃발/지목; zoom/pan→tap 중복없음; 결과→focus 복구.
- 최종 기대·예외: 44px actions, 공개 label만, 색 이외 구분, 긴 번역 overflow 없음.
- 테스트 경계·계층: InputController / DOM Grid / E2E+수동.

## TS27: 성능·설정 snapshot (US15)

- 목적: 성능·설정 snapshot의 관찰 가능한 행동을 보장한다.
- 전제·역할: 미니 PC 사양·build commit·10k seed·k6, 운영자.
- 단계와 각 결과: 설정수정→기존match 불변; newmatch→새hash; 부하증가→admission cap.
- 최종 기대·예외: 생성p95≤100ms/입력p95≤20ms 목표와 실패율·global RTT 별도 기록.
- 테스트 경계·계층: RulesLoader / BenchHarness / 벤치+k6.

## TS28: 백업·복구·migration (US16)

- 목적: 백업·복구·migration의 관찰 가능한 행동을 보장한다.
- 전제·역할: 별도 빈 DB·암호화 dump·이전 앱, 운영자.
- 단계와 각 결과: pg_restore→무결성; migration→이전앱 호환; image rollback→대표 API 성공.
- 최종 기대·예외: RPO24h/RTO2h 목표 실측, checksum·외부매체, DB host포트0.
- 테스트 경계·계층: BackupRunbook / SqlxRepository / 통합+운영훈련.

## TS29: 이벤트·삭제·보존 (US16)

- 목적: 이벤트·삭제·보존의 관찰 가능한 행동을 보장한다.
- 전제·역할: 중복 event_id·30일/180일 데이터·delete account, 운영자.
- 단계와 각 결과: 중복저장→한 건; retention 실행→삭제/집계; account삭제→토큰철회·식별자제거.
- 최종 기대·예외: 정답·IP·토큰 미포함, 비필수 동의거부면 client 분석0, 백업잔존 고지.
- 테스트 경계·계층: EventRepository / RetentionService / 통합.

## TS30: 타입·코어 경계·TDD CI (US15)

- 목적: 타입·코어 경계·TDD CI의 관찰 가능한 행동을 보장한다.
- 전제·역할: public schema 변경·검사 pipeline, 기여자.
- 단계와 각 결과: DTO 변경→TS생성 diff; unsafe internal DTO→검사실패; Red→Green 증거 PR 첨부.
- 최종 기대·예외: 도메인 infra 의존0, coverage95/80 목표, 승인전 제품파일 CI거절.
- 테스트 경계·계층: TypeGenerator / CI / 정적검사+CI.

## TS31: 최소 권한·정보 allowlist (US01)

- 목적: Google·Apple·카카오·네이버가 필요한 정보만 요청/보관한다.
- 전제·역할: 어댑터별 authorize URL, 콘솔 권한 체크리스트, 불필요한 claim이 포함된 토큰/profile fixture.
- 단계와 각 결과: Google/Kakao → openid만; Apple → name/email scope 없음; Naver → 기본 id만; claim 매핑 → identity digest/내부 id/닉네임만; 공개 API/DB/로그/event 검사 → 이메일·실명·사진·전화·비밀번호 없음.
- 예외: Apple 철회용 refresh token은 CredentialVault에서 암호화 보관, 공개 응답/로그/내보내기에 없음. 콘솔 설정과 4개 실제 계정 검수도 수행한다.
- 경계·계층: OAuthProvider / IdentityMapper / CredentialVault / 계약+실DB+수동.

## TS32: OAuth 트랜잭션 바인딩·재전송 (US01)

- 목적: 로그인 CSRF·callback replay·code 탈취를 거절한다.
- 전제·역할: 브라우저 A/B, provider/intent 다른 state, 5분 경계, 동시 callback.
- 단계와 각 결과: 누락/위조/다른 브라우저 state → 거절; 만료/재사용/다른 provider나 link intent → 거절; 동시 정상 callback → 1회만 소비; 허용 없는 return URL → 거절; Google verifier 불일치 → 거절.
- 예외: 오류/취소도 거래를 소비, callback token/code/body 로그 없음; form_post 도입 시 전용 cookie 경계 검증.
- 경계·계층: AuthTransactionRepository / AuthService / 통합+E2E.

## TS33: 제공자 신원 검증·공급자 추가 (US01)

- 목적: 검증되지 않은 token/profile과 공급자 혼동을 막는다.
- 전제·역할: JWKS rotation, 틀린 sig/alg/iss/aud/azp/nonce/exp/sub, Naver 실패/빈 id, 비활성 provider.
- 단계와 각 결과: 각 변조 fixture → 거절; 검증된 응답 → 최소 identity; token endpoint 실패 → 계정/세션 생성 없음; 알 수 없는 provider → allowlist 거절; fake 새 adapter 등록 → AuthService 변경 없이 계약 재사용.
- 예외: OIDC 아닌 Naver token을 JWT로 신뢰하지 않음; 오류는 안정 코드, raw 응답 미노출.
- 경계·계층: OAuthProvider / ProviderRegistry / 계약+통합.

## TS34: 계정 연결·해제 (US01)

- 목적: 같은 이메일/닉네임으로 계정이 자동 합쳐지거나 탈취되지 않는다.
- 전제·역할: 계정 A/B, 같은 이메일 fixture, 다른 subject, 최근 재인증 세션.
- 단계와 각 결과: 독립 제공자 로그인 → 별도 계정; A가 재인증 후 새 provider 연결 → A에 추가; B에 연결된 subject → conflict; 마지막 수단 해제 → 거절; 두 callback 레이스 → DB unique 보호.
- 예외: link 시작 시 계정과 intent 고정, 중도 세션 변경은 거절, 성공 후 세션 회전.
- 경계·계층: AuthService / AuthIdentityRepository / 실DB+E2E.

## TS35: 내 정보 조회·계정 삭제·토큰 철회 (US01/16)

- 목적: 추가 개인정보 없이 내 정보에서 본인 계정·전적·현재 동의를 확인하고 목적 종료 시 삭제한다. 파일 다운로드는 제거한다.
- 전제·역할: 여러 세션/제공자/순위/이벤트/백업, revoke 실패 fixture.
- 단계와 각 결과: 일반 유효 세션의 내 정보 조회 → 본인 최소 view, credential/subject/숨은 판 제외; 파일 버튼/다운로드0·구 export/replay API404; 민감 변경 재인증 후 delete → 전 세션·identity·닉네임/순위 연결 제거; Apple revoke → credential 제거; 공급자 장애 → 로컬 삭제 완료, 제한 retry/수동 안내; 백업 restore → 삭제 tombstone 재적용 후 ready.
- 예외: 철회 queue 최대24h·백업 최대28일 고지, 서명 없는 Apple 알림 거절, 삭제 완료 여부를 정확히 표시.
- 경계·계층: AccountService / CredentialVault / RetentionService / 실DB+E2E+복구훈련.

## TS36: 로그인 없는 로컬 연습·화면 기준 (US01/08/10/11/13)

- 목적: 인증/광고 동의 부담 없이 로컬 연습과 접근성 설정을 제공한다.
- 전제·역할: 비로그인·광고 거부·provider 장애·캐시 유무, 360/768/1440px 화면.
- 단계와 각 결과: 로컬 연습 → 서버 계정/identity 생성 없음; 온라인/공식 제출 → 로그인 안내; OAuth 취소 → 링크/언어 유지; 광고 거부 → 게임 가능; 18개 참조 화면 상태 → 보안/규칙 명세와 일치.
- 예외: 무계정 결과 자동 업로드 없음, 로그인 후 명시적 제출만; 첫 오프라인 미캐시 안내; 4개 필수 제공자 노출, 선택 분석/광고 별도.
- 경계·계층: AuthPort / Router / StoragePort / UI E2E+시각·키보드 수동.

## 운영자 서비스 후속 인수 시나리오 (FR16 / NFR01/02/05/07/08)

[ADR0111](../adr/0111-operator-network-and-service.md)·[설계22](../design/22-operator-service.md)의 구현 단계에서 다음 기존 TS의 운영자 경계를 확장한다. 아래는 실행 예정 인수 조건이다.

| 기존 시나리오 | 후속 행동과 기대 | 검증 경계 |
|---|---|---|
| TS20/31 | 일반 게임 세션·위조/철회 운영 세션·오염 Origin/CSRF·무권한 역할 → 관리 API 거절. DB 역할 교차 시도와 임의 SQL/DDL 거절 | 운영자 인증/권한·HTTPS·실DB |
| TS28 | 공개 origin/Edge·게임에서 운영 API 접근, 외부 DB 직접 접근 → 차단. 승인된 사설 접근 및 지정 서비스 통신 → 성공. 운영 서비스 중지/조회 폭주 중 게임 WS·결과 저장 지속, quarantine 사용자 데이터 조회 차단·격리 상태 표시 | Docker 네트워크/방화벽·실DB/WS·실제 호스트 |
| TS29/35 | 원본 보존 만료·탈퇴/철회 후 운영 조회에서 해당 데이터 제거/차단. 익명 집계의 기간·표본·stale·missing 구분. 관리 DTO/로그/감사에 정답·seed·credential/과잉 개인정보 없음 | 제한 view·보존/권리·DTO/감사·실DB |
| TS30 | 독립 서버/웹 빌드, 게임 공개 origin/정적 자산/캐시에 운영자 API/화면 없음. 게임 기존 기능 회귀 및 관련 CI/coverage | workspace·빌드 산출물·라우트·E2E |

## 결정 사항

TS01~36을 백로그 이슈와 PR 검증 근거에 연결한다. fake는 도메인 경계에 주입하되 DB·WS 통합은 실제 구현체로 확인한다. 단위·속성·E2E·수동·성능을 서로 대체하지 않는다.

## 열린 질문

실제 저사양 모바일 모델, 미니 PC 사양, 외국어 검수자와 CMP 테스트 계정이 필요하다. 준비되지 않은 환경의 테스트는 통과로 기록하지 않는다.

TS16 확장(#93): [ADR0042](../adr/0042-unknown-result-details.md)의 unknown abort는 elapsed/own 모두 null·server_failure/abort/false다. 부분 null/타 reason/outcome/true·오염은 fail-closed. 이전 migration known행 보존·16개 통계 null패턴·writer 충돌·삭제 비복원·본인200/타인404·8언어 숫자 미생성·actual PG/HTTPS PC/mobile를 검사한다. SQL fixture는 계약 검증이며 실제 프로세스 재시작의 증거가 아니다.


TS16 확장(#107): [ADR0049](../adr/0049-reconnect-integration-exit.md)의 두 실제 WS upstream EOF 이후에 clock을 진행하고 abandoned/draw/completed:true·known own/elapsed·active0/final1/anchor를 검증한다. 쿠키만 새 context의 ID없는 최신 조회·8언어/모바일·추가 clock/OS restart 불변과 상위18 출구를 [검증107](../verification/107-reconnect-integration-exit.md)에 연결한다.


TS17/18의 #109 foundation은 [ADR0050](../adr/0050-bounded-native-daily-replay.md)에 따라 server published snapshot과 기존 native/WASM golden을 같은 Rust로 재생한다. metadata/identity/time 불일치·미완료는 거절하고 정상 rejected 클릭/정확한 중복은 core 계약을 유지한다. caller timeout/cancel 뒤 actual worker permit을 유지하며 첫 유효 완료/공식 시간/DB/웹 제출은 후속19에서 통합 검증한다. [실행109](../verification/109-bounded-native-daily-replay.md).


#112 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0052](../adr/0052-daily-first-completion-store.md) → immutable accepted publication/worker payload binding·실제PG 첫 완료/attempt·권한/삭제·7일/90일/동시성 → [검증112](../verification/112-daily-first-completion-store.md). HTTP/timing/순위/rights export/UI는 다음 필수 하위다.


#114 FR01/09/10/16·NFR01/02/05/07·TS17/18/20/29/31/34/35/36 → [ADR0053](../adr/0053-personal-game-data-export.md) → 본인 game export bounded pages/raw·기존 auth transaction/fresh proof·삭제/만료/CPU 수명·명시 다운로드 → [검증114](../verification/114-personal-game-data-export.md). 공식 데일리 수집/timing/순위는 다음 하위다.


TS35 과거 검증 이력(#114, 현재 화면/제거는 ADR0081/83으로 대체): 본인에 속한51개 이상 online/daily 기록과 타인/만료/손상 기록을 실제PG에 준비한다. nickname 없는 최근 인증도 페이지/내보내기를 허용하며 다른 account/session revision·300초 경계·동시 삭제/철회는 거절한다. record UUID tie/커서 진행·raw exact7일/NULL/metadata-digest 결합과 record90일을 검사한다. HTTP가 데이터를 얻은 뒤 실제 session이 바뀌거나 barrier가 철회되면 응답을 commit하지 않는다. 실제 HTTPS 설정 버튼으로 PC/mobile·8언어에서 파일의 본인 기록/비밀 제외를 검사하고, 중간 page/raw 실패·반복 cursor·상한 초과·응답 직전 계정 전환은 파일이 생기지 않는지 확인한다. 정상 빈 목록과 upstream/DB 실패를 구분한다.


#116 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0054](../adr/0054-authenticated-daily-submission-http.md) → closed 인증 Daily definition/submit/own·accepted snapshot/공유 bounded CPU·첫 완료/Practice·현재 세션 응답 장벽 → [검증116](../verification/116-authenticated-daily-http.md). trust는 verified_completion이며 ticket/heartbeat/순위/명시 UI는 후속19다.

TS17/18 확장(#116): 고정 POST와 실제 현재 세션/닉네임·CSRF로 accepted definition→공유 replay→첫 완료/같은 attempt/다른 attempt Practice→own/rights export를 연결한다. malformed/추가 필드/2MiB/버전/metadata·타인/revision/철회/삭제·CPU/SQL/기한/rate·최종 proof와 clock 역행을 검사한다. 원래 attempt와 receipt attempt를 구분하고 client elapsed를 verified_time으로 사용하지 않는다. 정상 own:null과 실패를 구분하며 실제PG/HTTPS로 같은 production 구성을 실행한다.


#118 FR09/10·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0055](../adr/0055-bounded-daily-time-authority.md) → pure time policy/bounded authority·actual native evidence/45초/TTL/immutable retry·철회/재시작 → [검증118](../verification/118-daily-time-authority.md). 이 단계는 공개 수집·DB·HTTP·UI를 활성화하지 않으며 후속 rights export 확장 뒤 순차 연결한다.

TS17/18 확장(#118): 단조 fake Clock과 actual native golden 완료를 사용해 ticket 시작/동일 재시도/교체·계정당1개/전체capacity·heartbeat15초/45초 정확 경계·중복 ack가 시각을 연장하지 않음·고정 countdown/duration TTL·elapsed 최소와 immutable finish digest를 확인한다. 동시 finish, revoked/다른 registry lease, 실제 invalidation barrier 동안 late bind, clock 역행/overflow·새 registry no-proof를 검증한다. 공개 시간이 수집되지 않는 foundation과 이후 실PG/HTTP 시간 기능을 구분한다.


#120 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0056](../adr/0056-daily-time-persistence-and-export.md) → rights-first nullable time/실PG sealed first completion·불변/본인export → [검증120](../verification/120-daily-time-persistence-and-export.md). 공개 시간HTTP·두 순위/UI·상위19는 후속이다.


#122 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0057](../adr/0057-authenticated-daily-timing-http.md) → 인증 start/heartbeat/submit-timed·same authority/reap/current proof/실PG → [검증122](../verification/122-authenticated-daily-timing-http.md). 순위/UI/상위19는 후속이다.


#124 FR01/09/10/16·NFR01/02/05/07/08·TS17/18/20/21/31/35/36 → [ADR0058](../adr/0058-public-daily-rankings.md) → public bounded 두 순위/accepted metadata·현재 nickname·secret 제외·실PG snapshot/index·[검증124](../verification/124-public-daily-rankings.md). 명시 공식 웹/대기/상위19 통합은 후속이다.


#126 FR09/10·NFR01/02/05/07/08·TS17/18/21/31/35/36 → [ADR0059](../adr/0059-accepted-daily-core-initialization.md) → accepted snapshot Native/WASM/worker·Rust 단일 규칙·strict16KiB/no fallback·golden parity → [검증126](../verification/126-accepted-daily-core-initialization.md). 공식 웹/대기·상위19 통합은 후속이다.

TS17/18 확장(#126): bundled와 다른 accepted countdown/hash/seed의 Rust golden으로 Native·실WASM·production worker 전체 view/입력/완료 replay를 비교한다. unknown field/손상 hash/버전/16KiB 초과는 거절하고 실패 뒤 snapshot은 not_started·다음 정상 init는 가능하다. 기존 두 인자 init와 offline 연습을 유지한다.


TS17/18/20/21/29/31/35/36 확장(#128): [ADR0060](../adr/0060-daily-client-and-explicit-pending.md)의 strict daily client·현재 account/revision 전후 proof와 terminal 만료/unsupported post-proof를 확인한다. 실제 production HTTPS PC/mobile8언어 설정에서 WASM 완료 후보→명시 계정 확인→서버 첫 완료/Practice·실패 보존·개인 기록 유지, 별도 실제HTTPS typed start/heartbeat/own/익명 두 순위를 검사한다. 자동 flush·공식 UI 완료를 가정하지 않는다.


#130 FR09/10/11·NFR01/02/05/06/08·TS17/18/19/20/21/26/36 → [ADR0061](../adr/0061-daily-rankings-ui.md) → 공개 두 순위 lazy 화면/무쿠키·UTC 새로고침·역순/취소/offline·미발행/빈/실패 구분·8언어 semantic table/긴 nickname → [검증130](../verification/130-daily-rankings-ui.md). 공식 시작/controller·본인 receipt/공유·상위19는 후속이다.


#132 FR01/09/10/11/16·NFR01/02/05/06/07/08·TS17/18/19/20/21/22/26/29/31/35/36 → [ADR0062](../adr/0062-official-daily-flow.md) → 명시 공식 시작/accepted WASM·단일 heartbeat/owner 수명·unverified 후보 선보존/같은 attempt 재시도·본인 receipt/두 시간 신뢰·allowlist 공유/8언어 → [검증132](../verification/132-official-daily-flow.md). 실제 OAuth/운영/사람 검증과 상위19 전체 출구는 별도다.

TS17/18/20/21/35 확장(#132): 현재 계정 확인 전 start=0, 중복 start=1, 응답 소실 재시도는 같은 attempt. 서버 accepted metadata/rules가 WASM 초기화 결과와 다르면 board/제출=0. heartbeat는 단일 순번·무중첩이며 완료는 진행 중 ACK를 기다린다. ACK null/실패 후 ticket=null, 화면 이탈/계정 revision/연결 변경은 즉시 abort·private view 제거, 늦은 이전 heartbeat/결과는 새 run을 변경하지 않는다. 종료 미완료는 저장/제출=0. 완료는 unverified first 후보를 먼저 저장하고 실패 시 보존·명시 재시도는 같은 attempt다. 다른 첫 local 후보는 삭제하지 않는다. Practice는 원래 서버 receipt를 표시한다. 본인 조회는 정상 없음/실패를 구분한다.

TS19/22/26/36 확장(#132): 공식 완료 시간은 receipt의 nullable verified_elapsed_ms만 사용하고 로컬 시간을 개인 참고로 표시한다. text/PNG는 미검증·완료 검증·시간 검증을 일관되게 표시한다. allowlist 밖 nickname/account/attempt/ticket/completion ID·seed/hash/정답/입력은 공유하지 않고 공유 동작은 daily 요청을 발생시키지 않는다. PC1440/mobile390의 실제 HTTPS/PG/WASM 보드 입력→첫 완료/Practice→503 보존·명시 재시도→8언어 본인 조회와 수평 넘침·offline private 결과 제거를 확인한다.


#134 FR16·NFR01/02/05/07/08·TS20/21/22/24/29/31/34/35/36 → [ADR0063](../adr/0063-event-domain-contracts.md) → closed client/server 권위·목적별 consent/identity·30일/달력13개월·bounded NSM/D7/완결성·domain95 누락 방지 → [검증134](../verification/134-event-domain-contracts.md). 실제 PG 수집/retention·권리/운영·상위20은 후속이다.

TS29 확장(#134): 최대1024byte/closed client draft에서 민감·server/essential/임의 payload 필드는 거절한다. analytics와 advertising의 각각 유효 consent revision이 발생/현재를 덮어야 한다. 같은 event_id의 동일내용/충돌/다른 ID, 원래시각30일·calendar13개월 정확 만료/월말/역행을 구분한다. NSM은 월요일주 clear/timeout 1:1 account+match2회이며 bot 포함·포기/abort/daily/client 제외; 양쪽 참여자/중복/오염/부분주·10000상한을 검증한다. D7은 별도 첫 정상 날짜 snapshot·정확+7UTC일/미성숙null·분모0/불완전 입력 거절·삭제 후 식별 입력 제거를 확인한다. 실제 event PG/삭제/HTTP/운영은 다음 하위 검증이다.


#136 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0064](../adr/0064-essential-event-store-and-rights.md) → committed PG source/동일account 잠금·불변 dedup/원래30일·default-deny optional·본인 typed event export/삭제 → [검증136](../verification/136-essential-event-store-and-rights.md). 자동 수집/물리retention/집계·상위20은 후속이다.

TS29 확장(#136): 실제 committed 본인 인간 match/daily source로만 필수 event를 만든다. 같은ID/다른내용 경합·새ID의 같은source 재시도는 accepted ID/received_at을 보존한다. account삭제와 같은 잠금/transaction·삭제/만료뒤재전송 비복원·exact30일·rollback/timeout·불변/essential CHECK를 실제PG로 확인한다. 기존 인증 export의 event 스트림은 own51개 페이지·현재session/recent auth·전후 proof·취소·strict 최소 DTO/32MiB 안에서 실제HTTPS 다운로드에 포함된다. optional runtime 수집은0이다.

#138 FR01/09/14/16·NFR01/02/05/07/08·TS15/16/17/18/20/21/29/31/35/36 → [ADR0065](../adr/0065-atomic-essential-event-producers.md) → 원본 transaction 안의 자동 essential 수집·UUID순 계정 잠금·공동 rollback·재전송 비복원·unknown OS 복구/본인 HTTPS 다운로드 → [검증138](../verification/138-atomic-essential-event-producers.md). 물리 보존·first-normal/NSM/D7·상위20 통합 출구는 후속이다.

TS29 확장(#138): direct/runtime·journal finish/unknown recovery·daily 첫 official은 source와 essential event를 함께 commit한다. 실제 PG event INSERT 실패는 source/active 삭제까지 rollback한다. 같은 source/attempt 재전송과 Practice는 최초 ID/received_at을 유지하고 raw 삭제/정확30일·원본90일 만료 후 복원하지 않는다. 반대 좌석 계정·batch는 UUID순 잠금이며 계정 삭제는 bot/인간 재생성 없이 반영된다. 실제 main OS kill/restart와 수동 capture 없는 HTTPS PC/mobile8언어 own 다운로드를 확인한다.

#140 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/35 → [ADR0066](../adr/0066-bounded-raw-event-retention.md) → 원래 occurred_at30일 물리 삭제·500개/transaction·2초/SKIP LOCKED·최소 row-lock 권한·main 별도 maintenance → [검증140](../verification/140-bounded-raw-event-retention.md). calendar13개월/first-normal/NSM·D7와상위20은후속이다.

TS29 확장(#140): 실제 PG의 exact30일·received 비연장·500+1/동시·잠긴row skip/backlog·SQLfail/Clockrollback/2초·취소 rollback·본인 논리 만료와 물리 삭제·원본/권리 유지·raw retry 비복원을 확인한다. main즉시/60초·cycle8batch/2초·진전0/skip tick/겹침·최소DML과physicalstartup출구를확인한다. 현재없는anonymous13개월집계는완료로계산하지않는다.


#143 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0067](../adr/0067-authoritative-metric-snapshots.md) → collection/30일 경계·RR/2초/10000입력·권위 first-normal 근거·NSM/D7 불완전 거절 → [검증143](../verification/143-authoritative-metric-snapshots.md). 새 개인 first marker/평생flag 없이 기존 source90일을 사용하며 익명 저장/13개월/운영조회·상위20 감사는 후속이다.


#145 FR01/16·NFR01/02/05/07/08·TS20/21/29/31/34/35/36 → [ADR0068](../adr/0068-anonymous-metrics-retention-and-operations.md) → same-RR 익명 scalar 집계·원래13달력개월/500개2초 정리·자동주기/로컬운영·계정삭제·상위20 감사 → [검증145](../verification/145-anonymous-metrics-retention-and-operations.md). optional21/외부42·25/26·27·미확정83/141은 별도다.


#148 NFR01/02/05/07/08 · TS15/16/20/21/31 → [ADR0069](../adr/0069-main-preparation-diagnostics.md) → 실제 child별 고유 로그·단조 단계/실패 상태·재시작 보존 → [검증148](../verification/148-main-preparation-diagnostics.md). 상위141의 미확정 준비 원인과 진단 보존을 구분한다.


#150 FR01/10/11/13·NFR01/02/06/07/08·TS18/19/24/26/31/35/36 → [ADR0070](../adr/0070-technical-storage-notice.md) → 읽기 전용8언어 실제 저장소/쿠키·footer/route/dialog·유지/삭제/메모리 대체 → [검증150](../verification/150-technical-storage-notice.md). 실제 CMP/전체 정책/외부147·상위21과83/141은 별도다.

TS24/19/18 확장(#150): footer에서 언어별 저장소 고지에 접근하고 설정 dialog와 같은 실제 범주/기간/삭제 안내를 읽는다. 읽기/닫기가 login/동의/전송/삭제를 실행하지 않고,30개 로컬 결과/명시 제출·5분/30일 쿠키·기록/캐시/로그아웃/계정삭제 범위·메모리 대체가8언어에 존재한다. PC/mobile/360px·keyboard/초점 복구·저장소 차단/서버 실패 뒤 로컬 연습이 계속 가능하다. 실제CMP/법적 정책 검수는147/21의 후속이다.


#152 FR11/13·NFR01/02/06/07/08·TS19/24/26/29/31/36 → [ADR0071](../adr/0071-purpose-consent-port.md) → 목적별 닫힌 current CMP port/재열기수명·8언어설정·실행앱미설정차단 → [검증152](../verification/152-purpose-consent-port.md). 실제CMP/계정탭/서버동의·선택수집/외부147·상위21은후속이다.

TS24 확장(#152): fake CMP valid analytics-only/advertising-only→해당목적만허용,unknown/denied/error/예외/추가필드/잘못된boolean→양쪽차단. 현재read가철회되면예전view와재열기late Promise가허용을복원하지않는다. pending/중복/실패/취소/dispose·구독오류를검사한다.8언어설정과실행앱unavailable/저장소차단·503/PCmobile에서추가선택요청없이실제로컬연습을계속한다. 실제CMP/계정탭/서버transaction통합은21/147후속이다.


#154 FR10·NFR01/02/05/07/08·TS18/20/26 → [ADR0072](../adr/0072-offline-fetch-diagnostics.md) → fixture 전용 respondWith/handled 독립 수명·원본 Promise/stream/반환/예외 보존·닫힌 진단 → [검증154](../verification/154-offline-fetch-diagnostics.md). 제품 원인 #83은 별도 OPEN이다.

TS18 확장(#154): 두 요청 응답 Promise의 역순 완료/거절과 handled·waitUntil의 독립 pending을 구분한다. native 동기 예외/반환값·원래 Promise를 보존하고 열린 ReadableStream body를 소비하거나 잠그지 않는다. 로그에 원시 URL/query/header/body가 없고 단조 시간을 유지한다. 실제 WASM PC/mobile 업데이트·캐시 삭제의 원래 인수 조건을 유지하며 성공 반복은 #83 원인 해결을 의미하지 않는다.


#156 FR01/10/11/13·NFR01/02/05/06/07/08·TS18/19/20/24/26/29/31/35/36 → [ADR0073](../adr/0073-consent-context-and-expiry.md) → 메모리 현재 context/revision/만료·계정탭/복원 취소·시계/타이머 정리 → [검증156](../verification/156-consent-context-and-expiry.md). 실제 CMP/서버 proof/선택 수집·외부147/상위21은 후속이다.

TS24 확장(#156): 검증 시작 때 capture한 현재 token과 목적별 receipt만 허용한다. 만료 경계·미래/잘못된 시각·시계 역행·낮은 revision/같은 revision 변조를 차단하고 이전 grant를 복원하지 않는다. 계정/세션/peer/숨김/복원·명시 reopen에서 token교체/진행abort/late차단을 관측한다. 만료 UI갱신·긴timer/cleanup·채널불가failclosed와무계정게임무차단을 확인한다.

TS18/20/26/30 확장(#161): 진단 CLI의 기존 CDP 모드와 명시적 pointer 모드를 구분한다. pointer는 실제 링크8회 입력/control·동일 fetch fixture·old 정지/재시작·완전한 native의 Warm Up 목적·원래10초 reload를 각각 기록하고 worker 시작/정지 명령·heap 부하를 넣지 않는다. 불완전 trace의 목적 횟수는null이며 actual 입력/재시작과 혼동하지 않는다. 종료0/제품 수정/유발군 reload는 별개다.


TS13/18/19/20/26/30 확장(#167): [ADR0079](../adr/0079-action-first-tutorial.md)의 현재 과제/버튼 우선·공개 expected 좌표 강조·8언어 위치 안내를 확인한다. PC/360px 첫 버튼은 스크롤 없이 보이고 기초 설명보다 앞에 있다. 실제 보드/안내 버튼·공격/지목/반사·완료/replay·언어/기초 펼침·잘못된 입력 거절·복귀 URL을 유지하며 사람이 이해했다는 판단은 #27에 남긴다.


#174 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0080](../adr/0080-session-consent-authority.md) → 서버 검증 port/현재 세션·서버 revision CAS/목적별 철회·원자 권한/2초·실PG/삭제 cascade → [검증174](../verification/174-session-consent-authority.md). 현재 동의 조회는177/178에서 연결하며 파일 제공은 제거한다. 실제 CMP/선택 이벤트 저장·상위21과83은 별도 미완료다.


## TS35 내 정보 전환 확장 · #177/#178

[ADR0081](../adr/0081-my-info-and-export-removal.md)에 따라 현재 인증 사용자가 내 정보에서 본인 계정·보관 전적·현재 동의를 조회한다. 일반 조회의 반복 OAuth 재인증은 없고 민감 변경의 최근 재인증은 유지한다. 닉네임 없음·비로그인·오프라인·세션 교체/삭제·역순 응답에서 개인 자료가 노출되거나 복원되지 않는다.

전적20개 경계/다음 cursor·타인/변조 cursor·정확90일·안정 최신순·기간/필터 전체 요약·0표본·승패/무승부와abort/cancel·사람/봇/확인 불가·통계null·공식/기기 연습을 구분한다. 클라이언트가 승률 규칙이나 공식 판정을 복제하지 않는다.

파일 다운로드 버튼/Blob/일괄collector/구DTO는 제거하고 세 public export/replay API는404여야 한다. 실제HTTPS에서 파일 다운로드 이벤트0·내 정보 화면조회·8언어/360px/PC·키보드·계정 삭제·공개캐시와무계정CMP재열기/철회를검증한다. 개인응답no-store/화면noindex·선택수집차단과기존게임/데일리공유는유지한다. 새제품검사는시나리오→실제Red→Green→Refactor→실PG/HTTP/E2E·coverage로검증하며설계검토로대체하지않는다.


#177 FR01/09/11/13/16·NFR01/02/05/07/08·TS17/19/20/21/22/24/29/34/35/36 → [ADR0082](../adr/0082-self-only-me-read-api.md) → 본인overview/history·90일/전체요약/20개·현재동의view·권한/철회/2초/실PG → [검증177](../verification/177-my-info-read-api.md). 화면과파일제거는178이다.


#178 FR01/09/11/13/16 · NFR01/02/05/06/07/08 · TS17~22/24/26/29/34~36 → [ADR0083](../adr/0083-my-info-client-and-export-removal.md) → 내 정보4화면·공통 기기 설정·game/self 인증 scope·메모리/취소·파일 UI/DTO/3 API 제거 → [검증178](../verification/178-my-info-pages.md).


#182 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0084](../adr/0084-bounded-consent-control-http.md) → 현재 cookie 세션의 동의 조회/서버 CAS 재검증·목적별/전체 철회 HTTP·기본 verifier 차단 → [검증182](../verification/182-consent-control-http.md). 선택 이벤트 at-write·실제 CMP/외부147·상위21은 후속이다.

TS20/21/24/29/31/35/36 확장(#182): v1 폐쇄4KiB 입력의 현재 조회/expected revision 재검증/목적별·전체 철회를 현재 cookie·Origin/CSRF로만 허용한다. 닉네임 없음/301초 일반 조회·client account/grant/TC 필드 거절·정상 unknown과실패구분·no-store/최소 projection을 검사한다. 서버 verifier 실패/timeout/caller취소는 기존 허용을 먼저 차단하고, 전체 철회는 한 revision/transaction으로 두 목적을 차단한다. 실제PG의 CAS/늦은 grant/다른세션/기한·역행/철회·동시자원한도와 실제HTTPS의같은운영adapter/미설정refresh503/권리/Meview연결을 검증한다. 선택 수집과실CMP활성화는 하지 않는다.


#184 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0085](../adr/0085-atomic-optional-event-storage.md) → 현재 세션/목적/revision의 같은 transaction 저장·별도 탭 상관키·불변 재시도·선택 raw30일/보존 → [검증184](../verification/184-optional-event-storage.md). 실제 CMP/공개 collector·외부147·상위21은 후속이다.

TS20/21/22/24/29/31/35/36 확장(#184): 검증된 ClientDraft와 서버 현재 세션/동의 revision을 같은 저장 transaction에서 검사한다. 탭 key와 auth session ID를 구분하고 client snapshot을 허용 권위로 받지 않는다. 목적 분리·발생 뒤 동의/기한/만료/역행·동일ID 한행/receipt 불변·다른 내용/owner 충돌·철회 뒤 duplicate 거절을 확인한다. 실제PG 잠금으로 철회/회전/logout/삭제·대기 중 시각/timeout/취소 경합과 cascade를 검증하며, 정확30일/500행·8batch·2초 보존과 제한 DML·UPDATE 불변·필수 이벤트 영향 없음을 확인한다. 실제 CMP/collector/광고는 활성화하지 않는다.


#186 FR01/13/16·NFR01/02/05/07/08·TS20/21/24/29/31/35/36 → [ADR0086](../adr/0086-consent-operation-deadline.md) → 동의 HTTP/전후세션/검증IO/두transaction의 동일 deadline·실제 backend 종료·공통 PG 기한 → [검증186](../verification/186-consent-operation-deadline.md). 실제 CMP/수집기·상위21/외부147·83은 후속이다.

TS20/21/24/29/31/35/36 확장(#186): 원래2초를 본문750ms·전후세션 확인·pool·verifier IO/두transaction에 새로 부여하지 않는다. 실제PG blocker를 해제하지 않은 상태에서 조회/갱신/목적별·전체 철회와 caller취소의 backend가 종료돼야 한다. 검증IO는잠금밖/사전차단commit·늦은CAS거절을유지하고 정상 연결/설정복귀·기존더짧은DB기한을확인한다. 다른API/공개DTO/기한·retry·브라우저flags를완화하지않는다.


#188 FR01/13/16·NFR01/02/05/07/08·TS20/21/22/24/29/31/35/36 → [ADR0087](../adr/0087-optional-event-http.md) → 폐쇄 단건/최소receipt·현재세션/같은transaction동의·원래기한/실제backend·실HTTPS → [검증188](../verification/188-optional-event-http.md). 실제CMP/브라우저자동수집·외부147·상위21/83은 후속이다.

TS20/21/22/24/29/31/35/36 확장(#188): 단건 선택수집은 현재cookie/Origin/CSRF·8locale/폐쇄입력·본문2048/draft1024·4동시/속도/no-store를검사한다. 서버가owner를선택하며같은transaction의현재동의/목적/revision·철회/만료/다른계정/동일ID불변receipt/충돌을확인한다. 전후권한/취소/clock역행과본문·세션·pool·실DB의원래2초/backend종료를확인한다. 실행verifierDisabled·실HTTPS미동의차단·브라우저자동수집0을유지한다.


#190 FR01/11/13/16·NFR01/02/05/06/07/08·TS19/20/21/22/24/26/29/31/35/36 → [ADR0088](../adr/0088-consent-and-event-client.md) → 현재self동의제어/화면·현재목적교집합/직전서버확인·단건취소/landing·Rust목적원천 → [검증190](../verification/190-consent-and-event-client.md). 실제CMP/광고·외부147/42·상위21/83은 후속이다.

TS19/20/21/22/24/26/29/31/35/36 확장(#190): nickname없는현재self권한의동의조회/갱신/CAS/목적별·전체철회와8언어·폐쇄응답/만료·이탈취소를검증한다. 선택기록은현재브라우저목적과직전서버grant둘다요구하며원래2초/한건/메모리만사용한다. 로그아웃·철회·목적/계정/revision변경·숨김/오프라인/화면이동/복원은취소하고늦은ack를버린다. 미설정CMP는선택요청0/탭key0·게임계속이며자동retry/영구queue를만들지않는다.


#192 FR10/11·NFR01/02/05/06/07/08·TS18/19/20/26/30/31 → [ADR0089](../adr/0089-error-document-pages.md) → 명시403/404·고정locale복귀/검색제외·공통문서분류/dev-preview실HTTP → [검증192](../verification/192-error-pages.md). 운영origin24·admin/외부147/42·상위21/83은 후속이다.

TS18/19/20/26/30/31 확장(#192):8locale의명시403/404·unknown문서안내와요청query/hash미반영·고정href복귀·title/noindex수명/첫방문을검증한다. dev/preview실HTML GET/HEAD4xx/헤더·known문서200·API/WS/assets pass-through와PC/mobile키보드·가로넘침/기존offlineUI를검증한다. 운영origin상태는24에서별도검수하고SW/제한시간/retry/flags를바꾸지않는다.


#194 FR12/13·NFR01/02/05/07/08·TS23/24/25 → [ADR0090](../adr/0090-ad-request-policy.md) → Rust 화면/빈도·양쪽 제한/예약 계획·폐쇄 JSON/생성 TS·native/WASM → [검증194](../verification/194-ad-request-policy.md). 실제 잠금/저장·화면/SDK·상위22/21/147은 후속이다.

TS23/24/25 확장(#194): Rust 요청 계획에서 첫3·이후 gap3, 계정/기기 교집합과 누락/이상 counter, 이미 예약된 결과/미확보 exclusive slot, 정상완료와 abort/tutorial, 현재화면·online/목적/SDK를 검사한다. 결과 예약의 다음 counter를 적용하면 no-fill 뒤 같은 완료와4/5판에서 재요청하지 못하고6판에서 다시 계획한다. 현재 입력값은 adapter의 관측이며 서버 권한/원자 저장을 대체하지 않는다. 같은 bounded/폐쇄 decoder와 정책의 native/WASM 실제 결과를 비교하고 실제 UI/SDK timeout/다중 탭 연결은 상위22 후속으로 남긴다.


#196 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 사용자 자동광고 승인·3판/H5 대체·script port/공개문서/현재목적/게임 새문서 경계 → [검증196](../verification/196-auto-ads-design.md). 제품 구현과 실제 CMP/운영147·상위22/21은 후속이다.


#199 FR12/13·NFR01/02/05/07/08·TS18/20/23/24/25/30 → [ADR0091](../adr/0091-adsense-auto-ads.md) → 자동광고 script port/현재권한·공개/보호문서 경계·기본0/실제root·194미사용제거 → [검증199](../verification/199-auto-ads-runtime.md). 실제 CMP/Google운영147·상위22/21·83/198은 별도다.

TS18/20/23/24/25/30 확장(#199): 기존 보호 문서에서 공개 화면으로 돌아와 SDK를 켤 때도 새 공개 문서를 먼저 연다. 최초/방문이력/queryhash의 문서 경계를 검사한다. 메모리 전용 학습/설정은 script0·기존SPA를 유지한다. auth초기loading/비동의/오프라인/hidden/activitybusy·업데이트locked는 신규 load0이며 locked/hidden만으로 활성문서를reload하지 않는다. 테스트script로safe1회→game새문서0과철회·실패/진행중 탐색·뒤로가기를실제브라우저에서검증한다.


#198 FR01/16·NFR01/02/05/08·TS20/29/34/35 → [ADR0092](../adr/0092-auth-bootstrap-cookie-ownership.md) → bootstrap의세션cookie쓰기분리/실제cookieCSRF·이전조회/재인증경합·새문서/명시삭제 → [검증198](../verification/198-auth-bootstrap-cookie-ownership.md). 원격단일원인/실제제공자42·83과구분한다.

TS20/29/34/35 확장(#198): 새 OAuth 재인증 세션이 발급된 뒤 이전 cookie를 캡처했던 조회가 완료되어도 최신 cookie를 지우지 않는다. 실제 browser cookie jar/실PG로 이전 세션은 guest·보호API거절, 새 세션은 새문서 본인화면·새명시삭제확인으로 검사한다. bootstrap CSRF는 실제 raw cookie에 바인딩해 무효cookie의 새login을 허용하되 cookie불일치·다른세션 proof·Origin/최근인증검사를 유지한다. 읽기는 세션cookie를 갱신하지 않고 명시logout/삭제는기존대로만료한다.


#202 FR11/13·NFR01/02/05/06/08·TS18/19/20/26/30/31 → [ADR0093](../adr/0093-public-locale-documents.md) → 공개24HTML/설정origin·canonical/hreflang/sitemap·private noindex/SPA head → [검증202](../verification/202-public-locale-seo.md). 실제도메인/정책/번역 최종검수·상위23/147/24와83은 별도다.

TS18/19/20/26/30/31 확장(#202): JS 없는8locale홈/규칙/저장소고지·고정언어/본문링크, origin 미설정/정확HTTPS설정/잘못된값거절, 공개allowlist reciprocal hreflang+x-default/en·sitemap·queryhash/host미반영, 보호/오류/실게임문서noindex와head/unmount/언어수명·HEAD/no-store, 모바일360/키보드/긴문구·기존PWA회귀를 검사한다.


#204 FR08/11/12/13·NFR01/02/05/06/08·TS13/18/19/20/23/26/30/31 → [ADR0094](../adr/0094-tutorial-guide-document.md) → 공개learn/학습쓰기0·명시고정locale시작/게임분리·32HTML/광고0 → [검증204](../verification/204-tutorial-guide-document.md). 실제색인/정책/전문번역·사람검수/83은별도다.

TS13/18/19/20/23/26/30/31 확장(#204): /{locale}/learn 첫방문·학습new/skipped/complete/저장소거부에서 소개 유지/mark0·gamecore/board초기화0,8언어/키보드360·광고0. 고정href진입/시작/복귀는queryhash를복사하지않고 실제tutorial만보드를시작한다. JSoff소개8/공개32·configuredSEO/sitemap·게임noindex·기존홈자동학습과초대복귀를유지한다.


#206 FR16·NFR01/02/05/07/08·TS20/21/28/31/35/36 → [ADR0095](../adr/0095-normal-shutdown-signals.md) → UnixSIGTERM/SIGINT 정상종료·private factory/child검증·fatal불변 → [검증206](../verification/206-normal-shutdown-signals.md). 활성게임drain/실제Docker·호스트24/83은별도다.

TS20/21/28/31/35/36 확장(#206): 실제 무작업main child의loopback liveness관측후 own PID의SIGTERM/SIGINT가4초 내정상exit로끝나며부모프로세스/다른자원을건드리지않는다. env격리·실패cleanup·계측profile전달, 기존fatal worker/owner-loss/HTTP/WS기한불변을검사한다. 활성게임drain/실Windows·Docker는후속이다.


## #208 정상 종료 drain

TS15/16/20/21/28/31/35/36: 첫신호→로비/registry입장직렬차단·queue/preparing취소·register ACK/discard·admission permit 반환·ready503/live200; 기존 입력/재접속/결과 조회 유지·저장Pending 중 종료금지/Saved 관측 뒤 종료; 저장실패/예상치못한actor종료/ownerloss·300초/5초상한 실패종료·성공runtime2초. 제어port/paused시간 및 실제main/PG/HTTP/WS로 검증한다. [ADR0096](../adr/0096-online-shutdown-drain.md). 실제Docker/호스트 검수는 별도다.


## #211 격리 배포 기반

TS15/16/18/19/20/21/26/28/31/35/36: 허용context source/locked빌드·secret제외, 파일secret누락/충돌·nonroot/read-only·DDL/DML분리/실migration·내부health·공개포트0·OAuth외부요청경로·32localeJSoff/개인querynoindex·403404실상태·API/WSproxy·hash캐시/필수헤더·실Dockerstop. 실제계정/Tunnel/호스트·성능/백업RPO/RTO는별도. [ADR0097](../adr/0097-isolated-container-deployment.md).

#213 FR16·NFR02/05/07/08·TS28/29/31/35 → [ADR0098](../adr/0098-encrypted-backup-verification.md) → 스트리밍 age/custom dump·원래28일/손상검사·격리 빈DB 복원 → [검증213](../verification/213-encrypted-backup-verification.md). 실제 서비스 복구/최신 삭제 기록/이전 release/별도 매체/RPO·RTO는 #25 후속이다.

#215 FR01/09/14/16·NFR01/02/05/07/08·TS15/16/17/18/20/21/28/29/31/35 → [ADR0099](../adr/0099-source-retention.md) → 원래7일/90일 source 정리·동일transaction coverage 보정·bounded maintenance → [검증215](../verification/215-source-retention.md). 실제 서비스 복구/최신 삭제 기록/별도 매체/RPO·RTO는 #25 후속이다.

#217 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0100](../adr/0100-recovery-quarantine.md) → 복구 gate 기본차단·최소 권리 원장 재적용/세션무효화·quarantine 유지 → [검증217](../verification/217-recovery-quarantine.md). 최신 원장 독립 내구·완전성/release와 실제 매체/RPO·RTO는 #25 후속이다.

## 웹내 처리·선택적 PWA 확장 (#219)

[ADR0101](../adr/0101-web-workflows-and-installable-pwa.md) · FR01/09/10/11/16 · TS17/18/19/20/24/26/30/36.

- 일반 탭에서 manifest/192·512·maskable/Apple 아이콘이 실제 MIME/상태로 제공되고 공개8언어 문서도 연결한다. 설치 시작 URL은 계정/query 없는 `/`이며 기존 언어로 복귀한다.
- 설정은 실제 prompt 전에는 브라우저/홈화면 추가 안내, prompt 후에는 명시 버튼을 제공한다. 사용자 클릭 전에 prompt0, 동기 클릭에서1회, 중복0; 취소/throw/reject/appinstalled/mediachange/구독 해제·dispose 후 늦은 promise를 검증한다. accepted와 실제 설치/앱창 실행을 혼동하지 않는다.
- 8언어 PC/모바일에서 설치 카드와 오류/취소 뒤 재이용·키보드/긴 번역 overflow를 확인한다. standalone 모드에서는 현재 앱 창 실행을 표시한다. 합성 설치 이벤트 시험과 실제 OS 설치를 구분한다.
- 내정보·데일리 결과·두 공식 순위를 웹에서 조회·새로고침하며 다운로드 이벤트0/PNG 버튼0이다. 결과 복사/텍스트 공유 취소 후에도 웹 카드가 남는다. 설치 없이 기존 기능을 이용한다.
- 실제 production HTTPS·배포에서 manifest/icons/CSP와 캐시된 오프라인 봇/데일리·공식순위 offline 안내/인증/API 비캐시·두탭 업데이트 회귀를 유지한다. #83과 실기기 설치/실제 OAuth 복귀는 별도 미완료로 보고한다.

#221 FR01/09/10/11/16·NFR01/02/03/05/06/07/08·TS17/18/19/20/24/26/30/36 → [ADR0101](../adr/0101-web-workflows-and-installable-pwa.md) → InstallPort/8언어 설정·one-shot gesture/상태·manifest/PNG/maskable/Apple·동일origin 정적 제공·사용자 PNG다운로드 제거/웹 공유 → [검증221](../verification/221-installable-pwa.md). 실제 OS 설치/외부 origin·OAuth와 #83은 별도다.

#83 입력 장벽 후보 · FR10/NFR01/02/05/06/07/08·TS18/20/26/30 → [ADR0102](../adr/0102-update-interaction-barrier.md) → native modal 전 prepare ACK 금지·busy/NACK·lease/focus 수명 → [대조 기록](../verification/83-activation-recovery.md). 실제 반복/전체 검증 전 수정 완료로 판단하지 않는다.

#225 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0103](../adr/0103-recovery-source-snapshot.md) → owner source UUID/일관된 캡처·원래 시각/출처 검증·공통 원자 재적용 → [검증225](../verification/225-recovery-source-snapshot.md). 독립 암호화 내구/항목별 expiry·최신 cutover/release·실제 운영 출구는 #25 후속이다.

#227 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0104](../adr/0104-encrypted-recovery-checkpoint.md) → 원래 expiry별 age checkpoint·원자 current·전체 인증 후 native 검사/적용 → [검증227](../verification/227-encrypted-recovery-checkpoint.md). 최신 동기 내구/cutover/release·실제 운영 매체/스케줄/RPO·RTO는 #25 후속이다.

#229 FR01/14/16·NFR01/02/05/07/08·TS20/21/28/29/31/34/35 → [ADR0105](../adr/0105-current-rights-snapshot-audit.md) → 전체 인증 후 같은 MVCC의 현재 원장 집합 비교·관측 요약/읽기 전용 → [검증229](../verification/229-current-rights-snapshot-audit.md). writer 정지/동기 내구·최종 cutover/release·실제 운영 출구는 #25 후속이다.

#231 FR16/NFR03/04/05/07·TS20/21/28/29/31/34/35 → [ADR0106](../adr/0106-controlled-recovery-resume.md) → OPS231-01~06·원본 fence/명시 재개·실제 main 부하/번들·비밀 비출력 점검/주기 실행 → [검증231](../verification/231-release-operations.md). 실제 장비·외부 계정·원본 미확인 장애의 완전성은 운영 검수다.

#233 FR12/13·TS20/21/23/24/25/30/35/36 → [ADR0107](../adr/0107-google-cmp-bootstrap.md)·[사용자 명시 승인](../workflow/approval-record.md) → Google공식public bootstrap/pause·현재TCF·새문서격리 설계. 제품 연결/실계정검수는 별도이며 설계 문서만으로 동작 완료를 주장하지 않는다.

#235 FR11/12/13/16·TS18/19/20/21/23/24/25/26/29/30/31/35/36 → [ADR0108](../adr/0108-full-viewport-update-interaction.md)·[ADR0109](../adr/0109-current-session-google-consent-evidence.md) → [WEB235-01~07](../verification/235-public-launch-wiring.md). 광고 요청 전 pause, 단일 태그/TCF 현재 문맥·목적 분리, 실제 DB의 현재 세션/CSRF/CAS/철회, 문서별 nonce/referrer와 오프라인 fallback,8언어 미게시/정책 escaping, active HTTP fixture 종료·PC/mobile viewport 장벽을 검증한다. 실제 Google SDK 성공으로 대체하지 않는다.

#237 FR11·TS18/19/20/26/30/36 → [이름 결정](14-naming.md) → [NAME237-01~04](../verification/237-liar-minesweeper-name.md): 표시명·공유/설치·8언어·모바일 피복과 기존 설치/저장 식별자 유지 검증.


## TS37: 공개 방 발견과 초대 복귀 (US17)

- 목적/전제: 공개/초대·만석/빈 방과 로그인 전 방문자.
- 행동/결과: 공개 목록 조회→초대 방/코드/내부 ID 없음; 생성/직접 코드 참가→명시 OAuth/닉네임/튜토리얼 뒤 같은 목적지 복귀; 방문만으로 자동 참가 없음.
- 예외/경계: stale 목록/만석/만료/32grapheme·2KiB/32KiB·목록20/제한을 구분. RoomPort/RoomService·HTTP/8언어 browser.

## TS38: 방 membership·역할·준비와 정원 (US17)

- 목적/전제: 정원2/3/4, 계정은 한 membership.
- 행동/결과:4명까지 참가·5번째 full; 본인 ready만 변경; stale revision/타인/중복 자리 점유 거절; 설정/입퇴장 때 ready 초기화; 방장 이탈 승계.
- 예외/경계: 추방자는 같은 방에 재입장 불가·bounded deny 목록, 방장/본인 위조/게임 중 추방 거절. 순수 RoomPolicy+현재세션/실PG.

## TS39: N명 원자 준비와 시작 (US17)

- 목적/전제:2~4명 ready와 보드 준비/권한 source 지연.
- 행동/결과: 방장 start→roster/규칙 고정→N권한/전량 자원·journal ACK 뒤 countdown; 일부 미준비/비방장 start 거절.
- 예외/경계: leave/unready/철회·capacity/보드 실패·old generation/중복 start·초기 WS 누락에서 판 일부만 시작하지 않는다. RoomService/Registry·실DB/TCP WS.

## TS40: 다인 동일 판·무작위 공격과 원래 source 반사 (US18)

- 목적/전제:2/3/4인·고정 RandomSource·합성된 두 lie와 proof worker.
- 행동/결과: own projection만 같은 opening; 자기/DNF 제외 한 명 균등 선정; 지정 target 필드 거절; failed candidate는 게이지 보존·재추첨 없음; 같은 UUID는 RNG/효과 재소비0.
- 예외/경계: 여러 source가 같은 victim에게 동시 공격해도 합계2상한; C의 지목은 그 lie의 원래 source만 반사; 다른 보드/공개 revision이 엉키지 않는다. RuleEngine/PolicyKnowledge·작은판 속성·실WS.

## TS41: 첫 완주 순간 순위·공동 순위·이탈 (US18)

- 목적/전제:3/4명의 다른 진행·동률·명시이탈·끊김과동시 입력.
- 행동/결과: 첫 clear commit에서 모든 opened_safe/결과 고정→나머지 칸 수 내림차순·1,2,2,4 공동 순위; 늦은 open/attack/재전송은 순위 불변. 시간 만료 동점 공동1위·opening 자체 전원 완주는 공동1위.
- 예외/경계: 지뢰/깃발/실수 횟수 타이브레이크 없음; DNF와 정상순위 분리; 같은 tick의 전원 유예 만료 abandoned·서버 장애 abort/null; 기존2인 승패 유지. Core/Clock/실PG.

## TS42: 같은 방 재대결과 진행 중 입장 (US17)

- 목적/전제: 진행/결과 상태·새 계정과 오래된 응답.
- 행동/결과: 여유석 새 참가→다음 판 대기만; 기존 round roster/seat 변경 없음; 결과→같은 room의 모두 unready→명시 start로 새 round/seed/countdown.
- 예외/경계: old ready/명령/결과/worker/나가기 ACK가 새 판을 덮지 않는다. 빈방 즉시 닫힘·poll로 idle만료 연장0. RoomPolicy/OnlineController·실WS/browser.

## TS43: 최소 공개·권한 철회·N인 결과 보존 (US17/US18)

- 목적/전제:4계정+타계정·방장/비방장·삭제/철회/재시작.
- 행동/결과: 현재 membership/round authority만 명령/개인 결과 접근; 공개 카드/roster는 게임 닉네임과 bounded 요약만; 삭제/90일/원래 보존 기준·retry 불복원 유지.
- 예외/경계: 타인 셀/flags/seed/lie source/RNG/초대코드·내부계정ID/세션은 공개·cache·로그0. 삭제닉네임 익명표지·과거 순위 재판정0. 실PG/HTTP/WS·DTO 검사.

## TS44: 8언어 다인 방 UI·접근성과 광고/PWA 경계 (US17/US18)

- 목적/전제:8언어·360/390/PC·키보드/터치·Google 준비 문서/PWA.
- 행동/결과: 방 목록/빈상태/초대/준비/방장/진행/공동순위를 텍스트로 식별; 본인보드+상대요약; locale 전환/새로고침은 같은 membership·서버순위 유지.
- 예외/경계: 수평 넘침/버튼 겹침·타인 보드 노출0; 새 보호문서의 로비~결과 광고 태그/요청0·online 응답/cache0·파일 다운로드0; SW prepare ACK/입력 장벽·실패 무차단. DOM/실HTTPS browser·기기223 별도.

## TS45: 수용량·장애 복구와 기존 모드 호환 (US17/US18)

- 목적/전제: 상한의 방/4인 WS·proof 지연·DB writer loss/정상 drain.
- 행동/결과: N석/권한을 전량 예약하거나 시작 거절; bounded 목록/송신/작업·late proof 폐기; 재시작의 N인 원래 시작시각/abort/자원 정리·정확히 한 번 저장.
- 예외/경계: 기존1:1/local bot/공식daily/내정보·v1/과거 초대·migration checksum 회귀0. CPU/메모리/동접·RTT 실측은26. Rust/native/WASM·실PG/HTTP/WS·전체CI.

## 운영자 콘솔 시나리오 (2026-12-21)

> 적용: pm-execution:test-scenarios · 입력: [운영자 콘솔 PRD](22-operator-console-PRD.md), [US19~30](17-stories.md#운영자-콘솔-이야기-2026-12-21), [설계23](../design/23-operator-console.md)
> 설계 단계 시나리오이며 실행 결과가 아니다. 우선도: Critical은 해당 단계 병합 차단, High는 운영 활성화 전 필수.

## TS46: 운영자 접근 계층 (US19)

- 목적/전제: credential을 저장하는 가상 WebAuthn authenticator·실제 PostgreSQL·HTTPS. 운영자 owner 1명, 등록하지 않은 패스키 1개, 비활성 운영자 1명, 일반 게임 계정·세션 1개. 우선도 Critical.
- 행동/결과: ① 공개 게임 origin과 Edge nginx로 `/api` 운영 경로 요청 → 404, 운영 응답 없음. ② 등록하지 않은 패스키·비활성 운영자의 패스키로 사용자 이름 없는 로그인 → 같은 401 `passkey_rejected`, 세션 없음. ③ 다른 운영자의 user handle에 자기 credential을 붙인 응답·서명 실패 → 세션 없음, 감사 운영자 ID는 검증된 경우만. ④ 정상 로그인 → `__Host-` Secure·HttpOnly·SameSite Strict 쿠키. ⑤ 유휴 30분·절대 12시간·로그아웃·비활성화 뒤 → 401.
- 예외/경계: 게임 세션 쿠키로 운영 API → 401. 흐름 쿠키 없는 응답·challenge 재사용·5분 지난 거래·다른 Origin·CSRF 헤더 누락 → 거절. 로그인·초대 확인 시작 10분 10회 초과 → 429. 운영자 서버에 Google 설정과 인터넷 출구 망이 없다. 실제 tailnet ACL 거부와 실제 기기 패스키는 P6 실환경에서 따로 확인한다.
- 테스트 경계: AccessService/PasskeyVerifier/OperatorStore · 실PG·HTTPS·Playwright.

## TS47: 초대·역할·재인증 (US20)

- 목적/전제: 활성 owner 없음/있음, viewer·moderator·owner 각 1명. 우선도 Critical.
- 행동/결과: ① 활성 owner가 없을 때만 bootstrap CLI가 30분 owner 초대를 만들고 코드를 1회 출력. ② owner 초대 → 새 운영자가 초대 코드와 패스키(`residentKey: required`)로 한 transaction에 등록, 초대 소비. ③ 역할 매트릭스의 모든 API를 세 역할로 호출 → 허용/403이 표와 정확히 일치, 403도 감사. ④ 재인증 필요 동작을 6분 전 인증 세션으로 호출 → 재인증 요구, 새 assertion 뒤 성공.
- 예외/경계: 사용/만료 초대 재사용 거절. 비활성 운영자는 owner가 그 행에서 만든 복귀 초대로 같은 운영자 ID에 초대 역할로 돌아오고 예전 패스키는 지워진다(#319·#322). 활성 운영자에게 복귀 초대를 만들면 409. 등록 중 상태가 바뀌면 거절하고 초대는 남는다. 마지막 owner 강등·자기 역할 변경 거절. 역할 변경 즉시 대상 세션 철회. 동시 역할 변경 revision 충돌 거절. 화면 버튼을 숨겨도 서버가 판정한다.
- 테스트 경계: InvitationService/Permission/AuditService · 실PG·HTTP·CLI.

## TS48: 운영 조회와 최소 정보 (US21/US22)

- 목적/전제: 활성 1:1·4인 매치, 대기열, 공개/비공개 방, 90일 전후 결과, 삭제 계정, 익명 집계, 작업 결과, 복구 격리 on/off. 우선도 Critical.
- 행동/결과: ① 대시보드 → ops listener snapshot과 view 값, 관측 시각. 실시간 매치 → 자리별 연 안전 칸/총수와 연결 상태(재연결 중·나감), 상대가 이미 보는 값과 같음. ② 게임 서버 중지 → 실시간 unavailable·마지막 관측 시각, 집계는 계속. ③ 이용자 검색(ID·접두·매치 ID) → 20개 cursor, 최소 필드. ④ 이용자/매치 상세 열람 → 감사 기록. ⑤ 격리 on → 이용자 조회 거절, 격리 상태만 표시. ⑥ 대시보드 운영 상태 → 진행 중·다음 점검 창, 표시 중·예정 공지 수, 꺼진 스위치, 미처리 신고 요약(#325). 격리 중에는 점검·공지·스위치만 보이고 신고 요약은 없음.
- 예외/경계: 응답 JSON·DOM·로그·감사 detail에 seed·지뢰·보드·lie·게이지·초대 코드·identity·digest·credential·세션·동의·IP가 0건. 90일 지난 결과·삭제 계정은 없음. 닉네임 접두 1자는 거절. `liar_admin_read`로 원본 테이블 SELECT 시도 → 권한 오류.
- 테스트 경계: LookupService/ReadModel/ops listener · 실PG·HTTP·DTO 검사.

## TS49: 제재 집행 (US23/US24)

- 목적/전제: 대상 계정이 대기열 대기·대기 방 참가·다른 방 진행 중인 세 상태, moderator/owner. 우선도 Critical.
- 행동/결과: ① 7일 정지 → 대기열·대기 방에서 즉시 제거, 진행 중 판은 정상 종료·결과 저장. ② 이후 빠른 대전·친구 방·다인 방 생성/참가/준비/시작·공식 데일리 ticket/제출·신고 제출 → 모두 403 `account_restricted`(종류·종료 시각·사유). ③ 내 정보·동의·로그아웃·계정 삭제 → 성공. ④ 닉네임 초기화 → 다음 요청이 온보딩 요구, 새 닉네임 후 정상. ⑤ `ends_at` 경과 → 자동 해제, 해제 명령도 즉시 반영.
- 예외/경계: 같은 `command_key` 재시도 → 한 건, 다른 내용의 같은 키 → 거절. moderator의 영구 정지 → 403. owner의 영구 제재에서 닉네임 재입력 불일치 → 서버 거절·감사, 닉네임 없는 계정은 계정 ID 끝 6자리로 확인. 서명 없거나 30초 지난 envelope → 거절. 제재 중 계정 삭제 → 제재 행 cascade. 8언어·360px·키보드·화면 낭독기 안내. SanctionGate 없이 조립되는 입장 경로가 없다(조립 테스트).
- 테스트 경계: SanctionGate/OperationsService/Lobby·Rooms·Daily HTTP · 실PG·HTTPS·WS·browser.

## TS50: 순위 제외와 기록 무효화 (US25)

- 목적/전제: 같은 데일리의 공식 완료 기록 3개, 순위 제외 대상 1명. 우선도 High.
- 행동/결과: ① 기록 무효화 → 공개 순위에서 즉시 제외, 순위 재계산. ② 복원 → 원래 위치에 다시 나타남. ③ 순위 제외 7일 → 그 계정의 모든 기록이 기간 동안 비노출, 기간 후 복원.
- 예외/경계: 원본 완료 기록·replay 보존 기한 불변. 무효화 중복 명령은 한 번만 적용. 본인 내 정보에는 기록이 남는다(표시 방식은 구현 이슈에서 확정). 매치 결과 재판정 없음.
- 테스트 경계: DailyRankings/OperationsService · 실PG·HTTP.

## TS51: 신고 접수와 처리 (US26/US27)

- 목적/전제: 같은 1:1 매치 상대, 같은 4인 방 참가자, 무관한 계정, 25시간 전 매치. 우선도 High.
- 행동/결과: ① 같은 매치 상대 닉네임 신고 → 202, 스냅샷 문자열 저장. ② 같은 방 참가자의 방 이름 신고 → 202. ③ moderator가 큐에서 닉네임 초기화와 함께 처리 → actioned·sanction_id 연결·감사. ④ 기각 → dismissed.
- 예외/경계: 무관한 계정·25시간 전 매치·자기 자신 → 거절. 중복 → 기존 한 건. 하루 11번째 → 거절. 정지된 신고자 → 403. 자유 텍스트 필드 없음. `player_reports` 스위치 off → 버튼 비활성·API 거절. 신고 수만으로 제재 없음. 신고 메뉴 배지 → 미처리 수(0이면 없음, 40시간 지난 미처리 강조, 격리 중 숨김), 백그라운드 읽기로 유휴 시간 불변(#325). 처리 시간 p90 → 처리 시각이 최근 30일 안인 신고만, 미처리 제외, nearest-rank, 처리 없으면 null·"—", 48시간 초과 강조(#328, KR3). 신고자/대상 삭제 → cascade. 플레이 중 UI 미표시, 8언어.
- 테스트 경계: ReportService/reports HTTP/OperationsService · 실PG·HTTPS·browser.

## TS52: 공지와 점검 (US28)

- 목적/전제: 8언어 중 en·ko만 있는 공지, 30분 뒤 점검 창, 진행 중 매치와 대기열. 우선도 Critical.
- 행동/결과: ① 공지 게시 → service-status에 ko는 ko, ja는 en 대체. ② 홈·방 목록·데일리·규칙·내 정보·대기/결과에 배너, 플레이·튜토리얼에는 없음. ③ starts_at → AdmissionGate Paused, 새 대기열·방 생성/시작·공식 데일리 시작 거절, 진행 판·재접속·결과 저장 계속. ④ ends_at → 자동 Open. ⑤ Paused 중 게임 서버 재시작 → Paused 복원.
- 예외/경계: en 없는 공지·제목 41 grapheme·HTML/제어/방향 제어 문자 → 거절. 점검 취소·즉시 종료. Paused 중 SIGTERM → 기존 drain으로 정상 종료. 공지 응답 15초 캐시, 운영자 정보 없음. 광고 문서 격리와 무관하게 동작.
- 테스트 경계: AdmissionGate/NoticeBoard/service-status HTTP · paused Clock·실PG·HTTPS·WS·browser.

## TS53: 기능 스위치 (US29)

- 목적/전제: 7개 스위치 기본 on, owner 2개 세션. 우선도 High.
- 행동/결과: ① `quick_match` off → 빠른 대전 시작 `feature_disabled`, 진행 판 영향 없음, 8언어 안내. ② `bot_backfill` off → 10초 뒤 봇 대신 대기 지속·취소 안내. ③ `ads` off → 공개 문서 광고 태그 준비·요청 0. ④ 다시 on → 즉시 복귀.
- 예외/경계: 같은 revision으로 동시 변경 → 한쪽 거절. service-status 실패 → 광고 요청 0(fail-closed), 다른 기능은 마지막 서버 판정 유지. 게임 서버 재시작 후 DB 상태 복원. moderator 변경 시도 → 403.
- 테스트 경계: SwitchBoard/OperationsService/web AdPort · 실PG·HTTPS·browser.

## TS54: 방·매치 운영 (US30)

- 목적/전제: 대기 방(부적절한 이름), 진행 중 4인 방, 진행 중 1:1 매치. 우선도 High.
- 행동/결과: ① 실시간 목록 → 방/매치 요약, 보드·게이지·lie·초대 코드 없음. ② 대기 방 종료 → 참가자 `room_closed_by_operator`, 목록에서 제거. ③ 진행 중 방 종료 → 현재 라운드 결과 저장 후 닫힘, 새 라운드 시작 불가. ④ 방 이름 초기화 → 기본 이름·준비 초기화. ⑤ owner 무효 종료 → 서버 abort와 같은 null 결과, 승패/순위 없음, 플레이어에게 운영 무효 표시.
- 예외/경계: moderator 무효 종료 → 403. 매치 ID 끝 6자리 불일치·참가자 닉네임 입력 → 버튼 비활성, API 직접 호출도 거절·감사. 끝 6자리가 같은 다른 매치 → 영향 없음(전체 ID로 실행). 입력 중 끝난 매치 무효 → 거절·"이미 종료된 매치" 안내·저장 결과 불변. 같은 키 재시도 → 한 번. 결과를 특정 플레이어에게 유리하게 바꾸는 API 없음.
- 테스트 경계: RoomService/MatchRegistry/OperationsService · 실WS·PG·browser.

## TS55: 감사·독립성·배포 경계 (US19~30)

- 목적/전제: 운영 compose와 게임 compose, 실제 PostgreSQL 역할. 우선도 Critical.
- 행동/결과: ① 모든 명령·민감 조회·로그인·거절이 감사에 남음, 성공 receipt와 succeeded 감사 100% 대조(감사 로그의 감사 대조 카드, #330: 7일·1분 경계, 같은 키 재전송은 한 건, requested·failed만 있는 receipt는 빠짐, receipt 0건은 "대조할 명령 없음", owner 외 403). ② succeeded 감사 쓰기 실패 주입 → 재시작 시 receipt로 보정. ③ 운영 스택 중지·재시작·조회 폭주 중 실제 WS 대전·결과 저장 정상. ④ 공개 웹 빌드 산출물·라우트·SW 캐시에 운영 라우트·DTO 문자열 0.
- 예외/경계: 게임 서버→admin-server 연결, Edge→ops listener, 운영 웹→DB 직접 연결 → 실패. `liar_app`의 `ops_admin` 접근, `liar_admin_auth`의 게임 테이블 쓰기, 감사 UPDATE/DELETE → 권한 오류. 호스트 공개 포트 0 유지. admin-server가 core/server crate에 의존하지 않음(cargo metadata 검사). 감사 detail에 개인정보 0.
- 테스트 경계: AuditService/배포 테스트/빌드 검사 · 실컨테이너·PG·WS. 실제 tailnet·호스트 방화벽은 P6.

### 운영자 콘솔 커버리지

| 요구 | 정상 흐름 | 경계 | 오류·보안 |
|---|---|---|---|
| FR19 | TS46·TS47 | TS47 마지막 owner·재인증 | TS46 공개/게임 세션 거절, TS55 감사 |
| FR20 | TS48 | TS48 90일·삭제·격리 | TS48 비밀 필드 0, 역할 SELECT 거절 |
| FR21 | TS49·TS50 | TS49 진행 판 유지·자동 해제 | TS49 서명·멱등·역할 |
| FR22 | TS51 | TS51 24시간·중복·상한 | TS51 무관 계정·정지 신고자 |
| FR23 | TS52·TS53 | TS52 재시작 복원·TS53 CAS | TS53 광고 fail-closed |
| FR24 | TS54 | TS54 진행 중 방 | TS54 권한·재입력 |

시험 자료: 가짜 OIDC 발급자 키, 가상 authenticator credential, 역할별 운영자 3명, 일반 계정 6개(신고자·대상·방 참가자), 고정 Clock, 1:1/4인 매치 fixture, 8언어 공지 문구.

## TS56: SIGNAL MINES 공개 보드 표현

- 동일 PublicCell에서 닫힘/열림/깃발/공개 지뢰가 일관된 texture로 표시된다. 공개 숫자, focus, 48px pitch, 줌/팬·키보드/터치 유지. 고대비·에셋 실패 시 접근 가능한 정적 보드 제공. 같은 공개 숫자는 실제 lie 여부와 무관하게 동일 렌더.
- 테스트 경계: BoardRenderer/Cell/Board·Pixi adapter, PC/mobile 브라우저.

## TS57: 공개 게임 사건 애니메이션

- 초기/중복 snapshot에는 새 사건 효과가 없고, 공개 지뢰 및 자기 공격/지목 확인에 효과가 발생한다. 숫자와 결과는 즉시 표시하며 기절·입력 시각은 공개 상태 기준. 모션 축소·unmount 시 효과 중지. 비밀 공격/lie 위치 신호 없음.
- 테스트 경계: 공개 상태 전이 및 FX 수명, 로컬/온라인/다인 fixture.

## TS58: 그래픽 통합·오프라인·반응형

- 1:1/다인 HUD·홈·방·튜토리얼·데일리·결과의 이미지와 동적 8언어 UI가 PC/360px에서 읽힌다. 실패/취소·draw의 중립 결과. 동일 버전 필수 아트 precache 및 캐시 오프라인 연습, 게임 광고0, 운영자 bundle 분리.
- 테스트 경계: asset packaging/Service Worker·Playwright. 전송량/프레임 목표는 관측 결과 기록.

## TS30 의존성 점검 확장 · #332

- 전제: lockfile 또는 의존성 선언 변경, 또는 마지막 점검 뒤 일주일. Actions가 꺼진 동안 로컬 검사로 실행한다.
- 단계와 결과: `cargo audit`·`yarn npm audit --all --recursive`(개발 의존성 포함) → 알려진 취약점 0. 새 권고가 나오면 실패한다. 버전 범위 안 갱신이나 최신 버전으로 먼저 고친다.
- 예외: 권고 ID 단위로만 두고 근거·재검토 기한·후속 이슈를 주석으로 남긴다. 같은 패키지의 새 권고는 다시 실패한다. 예외 없이 실패를 무시하는 플래그는 쓰지 않는다.
- 테스트 경계: 의존성 그래프(`cargo tree`·`yarn why`)·감사 명령·PR 기록.

## TS20 보안 응답 헤더 확장 · #335

- 전제: 게임 nginx(공개 origin 있음·없음, Google 모드)와 운영자 nginx. [ADR0115](../adr/0115-security-response-headers.md).
- 단계와 결과: 공개 origin이 있는 빌드의 응답 → `Strict-Transport-Security: max-age=31536000`, origin 없는 빌드 → HSTS 없음. 문서 → `Cross-Origin-Opener-Policy: same-origin`, Google 모드 광고 문서(홈·규칙·동의 200)만 `same-origin-allow-popups`. 모든 응답 → 기기·센서·결제 13종을 막는 `Permissions-Policy`, 각 헤더 한 번.
- 브라우저: 다른 출처 페이지가 `window.open`으로 연 게임 창 → 서로의 `opener`·창 참조가 끊긴다. 게임 문서의 위치·카메라 권한 → `denied`. 운영자 콘솔은 같은 헤더에서 패스키 로그인·등록과 초대 코드 복사가 된다.
- 예외: 시험 fixture(localhost)는 HSTS를 보내지 않는다. 실제 도메인·Cloudflare·실제 광고 태그는 #24·#147.
- 테스트 경계: 설정 생성 단위 시험(`deploy/tests/test_security_headers.py`)·Docker nginx smoke·Chromium·운영자 Playwright.

## TS21 요청 제한기 정리 확장 · #337

- 전제: 게임 HTTP API의 세션·계정별 초당 상한(결과·데일리·내 정보·동의·이벤트·신고·로비·로그인 시작).
- 단계와 결과: 같은 초에 많은 요청 → 오래된 키 정리는 그 초에 한 번만 한다. 매 요청 정리하던 이전 방식과 같은 순서의 요청에 같은 답(허용·`Limited`·`Unavailable`)을 준다. 공개 방 목록이 시각을 먼저 옮겨도 만료된 키는 정리된다.
- 예외: 표가 가득 차면 새 키는 `Unavailable`이고 기존 키는 밀려나지 않는다. 시계가 거꾸로 가면 `Unavailable`이다.
- 응답 헤더: 인증·동의·내 정보·이벤트·신고·서비스 상태 응답에 `Cache-Control`·`Referrer-Policy: no-referrer`·`nosniff`가 그대로 붙는다.
- 테스트 경계: 단위(`request_rate`·`auth_start_rate`·`lobby::http_rate`, 이전 방식 모델과 5000개 요청 비교)·HTTP 통합.

## TS27 첫 화면 묶음 확장 · #338

- 전제: 빌드한 게임 웹. 첫 화면 JS는 `index.html`의 module script와 modulepreload 파일의 gzip 합이다.
- 단계와 결과: 홈을 연다 → 방 화면 코드(보드·전투 HUD·신고 버튼)는 아직 읽지 않는다. `/rooms`로 간다 → 제목과 "준비 중" 안내 뒤 방 화면이 보인다. 방 화면 파일은 precache 목록에 있다.
- 응답 읽기: JSON이 아닌 답·너무 큰 답·잘못된 JSON은 `unavailable`·`malformed`, 호출자가 그만두면 `cancelled`, 읽는 도중 끊기면 `interrupted`다. 로그인 요청은 앞의 둘을 다시 시도하지 않는 실패로, 뒤의 둘을 다시 시도할 수 있는 연결 실패로 본다.
- 예외: 숫자 형식기는 언어·옵션별로 하나를 다시 쓰고 8언어 표시 문자열은 그대로다.
- 테스트 경계: Vitest(`app-rooms-lazy`·`json-response`·`auth/http`·`number-format`)·빌드 크기 측정·Playwright 게임 E2E.

## TS48 운영자 콘솔 새로고침 비용 확장 · #339

- 전제: 대시보드·실시간·점검 화면의 10초 백그라운드 새로고침, 실PG의 `ops_read.recent_activity`.
- 단계와 결과: 탭이 숨는다 → 10초가 지나도 다시 읽지 않는다. 다시 보인다 → 바로 한 번 백그라운드로 읽고 이후 10초마다 읽는다. 화면을 떠나면 → 보이기 상태가 바뀌어도 읽지 않는다.
- DB: `auth_accounts_created_at` 인덱스가 있고, 순차 읽기를 끈 실행 계획에서 24시간 신규 가입 수가 이 인덱스를 쓴다.
- 글꼴: 운영자 웹 빌드의 CSS에 `.woff` 대체 주소가 없고 배포물에 `.woff` 파일이 없다. woff2 글꼴은 그대로 실린다.
- 테스트 경계: Vitest(useRefresh·보이기 port)·실PG(admin-server lookup)·빌드 산출물 검사·운영자 Playwright.

## TS55 운영자 보존 정리 확장 · #340

- 전제: 실PG, 운영과 같은 권한(`admin-grants.sql`). 보존 값은 법률 검토 전 제안인 1년이다.
- 단계와 결과: 1년 하루 전·1년 하루 뒤 감사와, 1년 넘게 비활성·최근 비활성·활성 운영자의 패스키를 만든다 → 정리를 한 번 돌린다 → 1년이 지난 감사와 1년 넘게 비활성인 운영자의 패스키만 지워지고 운영자 행은 남는다. 같은 정리를 다시 돌리면 0행이다.
- 상한: 기한이 지난 행이 상한보다 많으면 한 번에 상한만큼, 오래된 것부터 지우고 나머지는 다음 번에 지운다.
- 권한: `liar_admin_auth`가 감사 표를 직접 DELETE/UPDATE하면 권한 오류다. `liar_admin_read`는 정리 함수를 실행하지 못한다. 범위 밖 상한(0·1001)은 거절한다.
- 주기: 운영자 서비스가 시작할 때 한 번, 그 뒤 1시간마다 정리한다. 실패해도 서비스는 계속 돌고 다음 주기에 다시 한다.
- 테스트 경계: 실PG(admin-server)·단위(멈춘 시각의 주기 작업)·운영자 배포 smoke.

## TS30 날짜 라이브러리 교체 확장 · #347

- 전제: 코어·서버의 날짜 처리가 chrono에서 jiff로 바뀐다([ADR0117](../adr/0117-date-library-jiff.md)). 바꾸기 전 chrono에서 같은 시험이 먼저 통과해야 한다.
- 코어 데일리: 2000·2024년 2월 29일, 0001-01-01, 9999-12-31은 허용한다. 1900·2100년 2월 29일, 4월 31일, 2월 30일, 13월·0월·0일·32일, 0000년, 모양이 다른 문자열은 `InvalidDate`다. 데일리 seed 고정값과 `yarn fixtures:check`가 그대로다.
- 서버: UTC 날짜는 1970~9999년의 정규 문자열만 받는다. 시각 0·`MAX_EVENT_TIMESTAMP`·자정 직전·직후의 날짜, 자정 시각, 13개월 뒤 만료의 달 끝 맞춤(윤년 포함)과 9999년 넘김 거절, 월요일 주 시작이 바꾸기 전과 같다. 지금 시각이 범위를 넘으면 데일리는 `Unavailable`이다.
- 의존성: 모든 기능·대상에서 `cargo tree -i chrono`가 비어 있다(바꾸기 전에는 `liar-core`·`liar-server`). `cargo audit --deny warnings`는 바꾸기 전 실패하고, 바꾼 뒤에는 lockfile에만 남은 chrono 경고 하나를 근거와 함께 예외로 둔 상태로 통과한다.
- 테스트 경계: 코어 통합 시험·서버 단위/HTTP/실PG 시험·native fixture 검사·감사 명령·WASM 크기 측정.
