# ADR0112 · 운영자 콘솔 범위·인증·집행 경계

- 상태: 설계 채택 (2026-12-21 사용자 선택), #260 설계 기록. 제품 구현은 단계별 후속 이슈.
- 선행: [ADR0111](0111-operator-network-and-service.md) · #258 CLOSED
- 대응: FR19~24, NFR01/02/05/06/07/08 · US19~30 · TS46~55 · [설계23](../design/23-operator-console.md) · [운영자 콘솔 PRD](../product/22-operator-console-PRD.md)

## 맥락

ADR0111은 운영자 웹/API를 사설 운영망에 독립 배포하고 처음에는 조회 중심으로 설계하도록 정했다. 변경 기능·운영자 인증 방식·역할은 후속으로 남겼다. 2026-12-21 사용자는 pm-skills로 상세 설계를 요청하면서 다음을 선택했다.

- 기능: 조회 4종, 이용자 제재, 공지·점검 모드, 방·매치 관리, "일반적으로 게임운영에 쓰이는 모든 기능"
- 인증: Tailscale + 패스키
- 역할: viewer / moderator / owner 3단계

## 결정

1. **범위**: FR19 접근·계정·감사, FR20 운영 조회, FR21 제재·기록 관리, FR22 신고, FR23 공지·점검·기능 스위치, FR24 방·매치 운영. 결제·재화·쿠폰·우편·채팅 모니터링·이메일/푸시·CS 티켓·대리 로그인·seed/정답 열람·결과 직접 수정·임의 SQL/쉘·규칙 실시간 편집·계정 삭제 대행은 제품 불변 조건과 충돌하므로 제외한다.
2. **접근과 인증**: 운영 origin은 Tailscale `serve`의 사설 HTTPS로만 제공한다(Funnel 금지, ACL로 운영자 기기 제한). 서버는 별도로 Google OIDC(`openid`만)의 subject digest 허용 목록과 WebAuthn 패스키(userVerification required)를 모두 요구한다. 최초 owner는 호스트 CLI의 1회용 초대로만 만든다. 이후 운영자는 owner 초대로 추가한다. 운영자 세션은 게임 세션과 키·쿠키·저장소를 공유하지 않는다.
3. **역할**: viewer(조회), moderator(제재·신고·공지·방 운영), owner(영구 제재·무효 종료·점검·스위치·운영자 관리). 민감 동작은 5분 이내 패스키 재인증을 요구한다. 마지막 owner를 보호한다.
4. **집행 경계**: admin-server는 게임 테이블에 쓰지 않는다. 모든 게임 상태 변경은 게임 서버의 내부 ops listener(ops 망 전용 bind, HMAC 서명 envelope, `command_key` 멱등)로 보내고 게임 서버가 DB와 메모리 상태를 함께 바꾼다. 권한 함수 `required_role`과 사유 코드는 `crates/ops-protocol` 한 곳에 둔다.
5. **데이터**: `ops_admin` schema(운영자·패스키·세션·초대·인증 거래·append-only 감사)는 admin-server의 `liar_admin_auth` 역할만 접근한다. 게임 데이터 조회는 `ops_read` security_barrier view와 `liar_admin_read` 역할로 제한하고, seed·credential·identity·세션·동의는 view에 없다. 게임 운영 테이블(제재·신고·무효화·공지·점검·스위치·receipt·작업 결과)은 게임 서버가 소유한다.
6. **플레이어 영향**: 정지는 새 입장(빠른 대전·방·공식 데일리·신고 제출)만 막고 진행 중 판은 끝까지 진행한다. 내 정보·동의·계정 삭제는 항상 허용한다. 공지는 플레이 중에 표시하지 않는다. 점검은 되돌릴 수 있는 `AdmissionGate` Paused 상태로 구현하고 기존 SIGTERM drain과 lock·취소 경로를 공유한다.
7. **디렉터리**: `apps/admin-web`, `crates/admin-server`, `crates/admin-protocol`(→`packages/admin-protocol`), `crates/ops-protocol`, `crates/server/src/{operations,reports}`, `deploy/admin/`, `tests/e2e/admin/`. admin-server는 `core`·`server`·공개 `protocol`에 의존하지 않는다.

## 결과

- 운영 조치를 DB나 쉘을 직접 만지지 않고 감사가 남는 경로로 수행할 수 있다. 판정 규칙은 게임 서버 한 곳에 남는다.
- 운영자 계정 탈취의 영향은 tailnet·Google·패스키·재인증·명령 상한·감사로 줄인다. 단일 미니 PC의 커널/관리자 권한 침해는 ADR0111의 공유 위험으로 남는다.
- 게임 서버에 내부 listener·SanctionGate·AdmissionGate·공개 service-status API·신고 API가 추가된다. 이 변경은 기존 1:1·다인·데일리·내 정보의 회귀 검사를 함께 요구한다.
- 광고 스위치는 [ADR0107](0107-google-cmp-bootstrap.md)의 공개 문서 태그 준비 앞에 service-status 확인을 추가한다. off이거나 확인할 수 없으면 태그 준비·광고 요청을 하지 않는다. 동의·문서 격리 계약은 그대로다.
- 개인정보 처리방침·약관에 제재·신고 처리 목적과 보존을 반영하기 전에는 P3/P5 기능을 운영 환경에서 켜지 않는다.

## 검증

TS46~55를 단계별로 실제 PostgreSQL·HTTPS·WS·브라우저(가짜 OIDC·가상 authenticator)에서 검증한다. 공개 빌드에 운영 라우트·DTO가 없는지, 망과 DB 역할 교차 접근이 거절되는지, 운영 서비스 중단 중 게임이 계속되는지를 확인한다. 실제 tailnet·Google callback·기기 검수는 P6(#24 연계)에서 하며 설계 기록 병합을 구현 완료로 보고하지 않는다.
