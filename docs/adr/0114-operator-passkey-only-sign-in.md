# ADR0114 · 운영자 콘솔 패스키 전용 로그인

- 상태: 채택 — 2026-12-27 사용자 지시, #321 설계 기록. 제품 구현은 #322.
- 대체: [ADR0112](0112-operator-console-scope-and-enforcement.md) 결정 2의 "Google OIDC(`openid`만)의 subject digest 허용 목록" 부분. 나머지 ADR0112 결정은 그대로다.
- 대응: FR19 · US19/20 · TS46/47 · [설계23 운영자 인증](../design/23-operator-console.md#운영자-인증) · [승인 기록](../workflow/approval-record.md)

## 맥락

ADR0112는 운영자 접근을 Tailscale 사설망, Google OIDC 허용 목록, 패스키의 세 겹으로 정했다. 2026-12-21 사용자가 고른 것은 "Tailscale + 패스키"였고 Google 단계는 설계에서 더한 것이다. 이 단계 때문에 다음 부담이 생겼다.

- 게임과 다른 Google OAuth client를 따로 만들고, 운영 origin(`https://liar-admin.<tailnet>.ts.net`)을 callback으로 등록해야 한다. Google이 이 주소를 받아 주는지는 등록해 봐야 알 수 있었다(설계23 열린 질문 1).
- Google client secret과 운영 digest 키라는 비밀값 두 개, 운영자 서버의 인터넷 출구 망(`admin_outbound`)이 필요하다.
- 운영자 계정은 이미 내부 DB(`ops_admin.operators`)에 있다. Google은 "초대받은 사람이 맞는지"를 확인하는 데만 쓰였다.

2026-12-27 사용자는 "어차피 폐쇄망인데 소셜로그인이 필요해? … 내부 DB의 계정이면 되는거잖아"라고 물었다. 에이전트가 Google을 빼고 초대 코드와 패스키만 쓰는 방식을 권했고, 사용자가 "운영자페이지 진행할 수 있는 모든 작업 진행해"라고 지시했다.

## 결정

1. **접근 계층**: 운영 origin은 지금처럼 Tailscale `serve`의 사설 HTTPS로만 연다(Funnel 금지, ACL로 운영자 기기 제한). 서버는 그 위에서 WebAuthn 패스키(userVerification required) 하나를 요구한다. 외부 신원 제공자는 쓰지 않는다.
2. **로그인**: 사용자 이름 없이 패스키로 로그인한다(discoverable credential). 서버가 빈 허용 목록의 challenge를 만들어 `__Host-` 흐름 쿠키로 그 브라우저에 묶는다. 응답의 user handle(운영자 ID)과 credential ID로 저장된 패스키 하나를 찾아 서명·카운터를 검증한다. 운영자가 활성이 아니거나 패스키를 찾지 못하면 모두 같은 거절이다.
3. **등록**: 초대 코드 입력 → 표시 이름·기기 이름 → 패스키 등록. 코드가 유효하면 바로 등록 단계로 간다. 등록 옵션은 authenticator가 credential을 저장하도록(`residentKey: required`) 요구한다. 초대 규칙(1회용, 만료, 발급 owner가 활성 owner, bootstrap은 활성 owner가 없을 때만)은 그대로다.
4. **복귀**: Google 계정으로 같은 사람을 알아볼 수 없으므로, owner가 운영자 관리의 비활성 행에서 **복귀 초대**를 만든다. 이 초대에는 대상 운영자가 정해져 있고, 그 코드로 등록하면 같은 운영자 ID가 초대 역할의 활성 상태로 돌아오며 예전 패스키는 모두 지워진다(#319의 복귀 transaction 유지). 일반 초대는 항상 새 운영자를 만든다.
5. **없애는 것**: Google OIDC 교환·JWKS, subject digest와 운영 digest 키, `ops_admin.operator_identities`, 인증 거래의 `oauth`·`verifying` 단계와 `state_hash`·`subject_digest`·`digest_key_version` 열, Google client 설정·비밀값, 운영자 서버의 인터넷 출구 망.

## 결과

- 사용자가 할 외부 설정이 Tailscale 하나로 준다. Google 등록 가능 여부를 기다리지 않아도 된다.
- 운영자 서버는 인터넷에 나가지 않는다. 비밀값이 두 개 줄고, 운영자 DB에 외부 신원 식별자가 남지 않는다.
- 보안은 사설망(기기와 tailnet 계정)과 패스키(기기 소유와 생체 인증 또는 PIN) 두 겹이다. 패스키는 피싱에 강하고 비밀번호를 저장하지 않는다. 계정 탈취의 영향은 지금처럼 재인증·명령 상한·감사·비활성화·Tailscale 그룹 제거로 줄인다.
- 잃는 것: Google 계정 정지로 운영자를 막는 외부 수단이 없다. 콘솔 비활성화와 Tailscale 그룹 제거가 그 역할을 한다. 같은 사람이 두 초대로 두 번 등록하는 것을 서버가 알아보지 못한다. 초대는 owner만 1회용으로 발급하고 감사에 남으므로 owner가 확인한다.
- 사용자 이름 없는 로그인에는 credential을 저장할 수 있는 authenticator가 필요하다. 휴대폰·PC의 플랫폼 패스키는 모두 저장한다. 저장하지 못하는 보안 키는 등록 단계에서 실패하고 그 이유를 화면에 보인다.
- 유일한 owner가 패스키를 모두 잃으면 다른 owner가 복귀 초대를 보내야 한다. 활성 owner가 남아 있으면 bootstrap도 거절하므로 owner는 두 명 이상, 패스키는 운영자마다 두 개 이상을 권한다(지금과 같다).

## 검증

TS46/47을 실제 PostgreSQL·HTTPS·브라우저의 가상 authenticator(credential 저장)로 검증한다. 사용자 이름 없는 로그인, 등록, 복귀 초대, 비활성 운영자와 모르는 패스키의 같은 거절, 흐름 쿠키 없는 응답과 재사용 거절, 로그인 상한을 확인한다. 배포 스모크는 운영자 서버에 외부 출구 망과 Google 설정이 없는 것을 확인한다. 실제 tailnet과 실제 기기의 패스키는 P6에서 확인한다.
