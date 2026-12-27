# ADR0115 · 보안 응답 헤더: HSTS·COOP·Permissions-Policy

- 상태: 채택 — 2026-12-27 사용자 지시("보완점에 대한 작업 바로 진행"), #335.
- 대응: NFR02 · [TS20 보안 응답 헤더 확장](../product/19-test-scenarios.md#ts20-보안-응답-헤더-확장--335) · [설계12 보안 응답 헤더](../design/12-security.md#보안-응답-헤더) · [설계23 배포 구성](../design/23-operator-console.md#배포-구성)

## 맥락

게임 nginx와 운영자 nginx는 이미 CSP·`frame-ancestors 'none'`·`X-Frame-Options`·`nosniff`·`Referrer-Policy`를 보낸다. 2026-12-27 점검에서 세 헤더가 빠져 있었고, 설계 문서에도 넣을지 말지 결정이 없었다.

- **HSTS**: 첫 http 요청을 가로채 사용자를 암호화 없는 연결에 묶어 두는 공격(SSL stripping)을 막는다.
- **COOP**: 다른 출처의 창이 `window.open`·`window.opener`로 우리 창 참조를 얻는 것(역 탭내빙, 창 안 iframe 수로 상태를 알아내는 XS-Leaks)을 막는다.
- **Permissions-Policy**: 페이지와 그 안의 iframe(광고)이 카메라·위치 같은 브라우저 기능을 쓰지 못하게 한다.

게임은 Cloudflare가 엣지에서 TLS를 끝내고 Tunnel로 nginx(http 8080)에 전달한다. 운영자 콘솔은 Tailscale `serve`가 사설 HTTPS를 끝내고 nginx로 전달한다. 로그인과 광고 이동은 팝업이 아니라 페이지 이동(`location.assign`)이다. 게임은 초대 링크 복사에, 운영자 콘솔은 초대 코드 복사에 클립보드 쓰기를 쓰고, 운영자 로그인은 WebAuthn 패스키다.

## 결정

1. **HSTS**
   - 게임: 빌드에 공개 origin(`VITE_PUBLIC_SITE_ORIGIN`)이 있을 때만 `Strict-Transport-Security: max-age=31536000`(1년)을 보낸다. 공개 origin은 점이 있는 실제 https 도메인만 받는다. origin 없는 로컬 빌드와 localhost에는 보내지 않는다. 브라우저가 localhost의 모든 포트를 1년 동안 https로 고정하는 일을 막기 위해서다.
   - `includeSubDomains`·`preload`는 넣지 않는다. 도메인의 다른 하위 도메인을 어떻게 쓸지 아는 사용자가 도메인을 정한 뒤 [출시 체크리스트](../workflow/launch-checklist.md)에서 결정한다. preload는 빠지는 데 몇 달이 걸린다.
   - Cloudflare 대시보드의 HSTS는 켜지 않는다. 같은 헤더를 두 곳에서 보내면 값이 어긋날 때 원인을 찾기 어렵다.
   - 운영자: `max-age=31536000`. 사설 https 주소 하나만 열려 효과는 작다. 비용이 없고 나중에 http를 실수로 열어도 브라우저가 https만 쓴다. 시험용 fixture(`https://localhost:8444`)는 같은 이유로 HSTS를 따라 하지 않는다.
2. **COOP**
   - 운영자: `same-origin`. 팝업과 외부 창이 없고 패스키는 브라우저 자체 화면이다.
   - 게임 기본: `same-origin`. 페이지 이동·`BroadcastChannel`·service worker 메시지는 영향이 없다.
   - Google 모드의 광고 문서(홈·규칙·동의, 200 응답): `same-origin-allow-popups`. 광고 클릭이 새 창을 열 때 그 창과의 연결은 남기고, 남이 우리 창을 연 연결은 끊는다. 실제 광고 태그 동작은 #147에서 확인한다.
3. **Permissions-Policy**
   - 공통으로 막는 기능: `accelerometer`·`camera`·`display-capture`·`geolocation`·`gyroscope`·`hid`·`magnetometer`·`microphone`·`midi`·`payment`·`serial`·`usb`·`xr-spatial-tracking`을 `()`로 둔다. 두 서비스 모두 쓰지 않는 기기·센서·결제 기능이다.
   - 게임은 그 밖의 기능을 적지 않는다. 클립보드 쓰기(초대 링크)와 광고가 쓰는 기능(`browsing-topics`·`attribution-reporting`·`join-ad-interest-group`·`run-ad-auction` 등), 영상 광고에 필요한 `fullscreen`·`autoplay`·`encrypted-media`·`picture-in-picture`는 브라우저 기본값을 따른다. 광고 측정과 수익을 이 헤더로 바꾸지 않는다.
   - 운영자는 쓰는 기능을 `(self)`로 적는다: `publickey-credentials-get`·`publickey-credentials-create`(패스키 로그인·등록), `clipboard-write`(초대 코드). 기본값과 같지만, 목록을 좁히는 사람이 이 셋을 막지 않도록 명시한다.
4. **위치**: 헤더는 nginx `server` 블록에서 한 번만 붙인다. `location`에는 `add_header`를 두지 않는다(nginx는 location에 하나라도 있으면 바깥 것을 물려받지 않는다). 경로에 따라 값이 다른 COOP와, 공개 origin에 따라 붙는 HSTS는 생성 설정(`deploy/render-nginx.mjs`)의 변수로 정한다. 값이 빈 변수의 헤더는 nginx가 보내지 않는다. API 응답에도 붙지만 브라우저는 문서에서만 쓴다.

## 결과

- 공개 뒤 https를 못 쓰게 되면 이미 방문한 사람은 최대 1년간 접속하지 못한다. Cloudflare가 엣지에서 항상 https를 제공하므로 받아들인다. 도메인이나 앞단을 바꿀 때는 이 값을 먼저 본다.
- 다른 사이트가 게임이나 콘솔을 새 창으로 열어도 우리 창 참조를 얻지 못한다. 팝업으로 결과를 돌려받는 흐름(예: 팝업 로그인)을 새로 만들면 이 결정을 다시 본다.
- 광고 iframe이나 주입된 스크립트가 카메라·위치 등을 요청하면 브라우저가 묻지 않고 거절한다. 새 기능을 쓰려면 목록을 고쳐야 하고, 시험이 그 변경을 잡는다.
- 헤더를 모르는 브라우저는 무시한다. 보호가 약해질 뿐 화면은 깨지지 않는다.

## 검증

설정 생성 단위 시험(공개 origin 유무, Google 모드 경로별 COOP, 두 nginx의 기능 목록), 실제 nginx 배포 smoke의 응답 헤더와 중복 없음, Chromium에서 다른 출처가 연 창의 `opener`가 끊기는 것과 위치 요청이 바로 거절되는 것, 운영자 브라우저 시험(같은 헤더에서 패스키 로그인·등록·복사)으로 확인한다. 실제 도메인·Cloudflare·실제 광고 태그는 #24·#147에서 확인한다.
