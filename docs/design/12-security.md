# 12. STRIDE 위협 모델

> 2026-11-21 다인전 확장: 이 문서의 보안 계약을 바탕으로 [설계20](20-multiplayer-rooms.md)·[ADR0110](../adr/0110-multiplayer-rooms-and-rankings.md)의 FR17/18·TS37~45를 추가한다. 새2~4인 경로는 단일 코어/최소 공개/기존 호환을 검증한 뒤 활성화하며 설계만으로 구현 완료를 주장하지 않는다.

#82 본인 결과 읽기는 [ADR0039](../adr/0039-authenticated-personal-result-read.md)의 Origin/CSRF·본인 참여·최소 DTO·전후 session proof·별도 authority 철회 barrier·전체2초/동시16/초당20회 상한을 따른다. 조회가 WS/로비 소유권을 교체하지 않으며 없는/타 계정/삭제/만료 결과는 같은404다.

> 대응: FR01/07/09/12~14/16, NFR02/07 · 자산: 숨은 판·세션·계정 개인정보·결과·가용성·백업.

```mermaid
flowchart LR
  subgraph Untrusted[비신뢰 브라우저 경계]
    Client[입력과 공개 상태]
    Third[광고와 CMP]
  end
  subgraph Edge[외부 공급자 경계]
    CF[Cloudflare HTTPS]
  end
  subgraph Origin[홈서버 신뢰 경계]
    API[인증과 검증]
    Actor[권위 MatchActor]
    DB[(PostgreSQL)]
    Backup[암호화 백업]
  end
  Client --> CF
  Third --> Client
  CF --> API
  API --> Actor
  Actor --> DB
  DB --> Backup
```

| STRIDE | 구체 위협 | 대응 | 검증 |
|---|---|---|---|
| Spoofing | 쿠키 탈취·room code로 seat 탈취 | 암호학적 토큰·hash 저장·HttpOnly/Secure·세션 소유 seat·epoch | TS20 세션/Origin |
| Tampering | client 승패·지뢰·게이지·시간 조작 | intent만 수신·타입/범위 검사·서버 tick·revision/dedup | TS21 잘못된 메시지 |
| Repudiation | 중복 명령·결과 부인 | command_id·server_seq·최종 결과 transaction·최소 감사 기록 | TS15 replay 중복 |
| Information disclosure | seed·상대 셀·실제 lie 값 노출, 로그 토큰 | public DTO 분리·응답 회귀 검사·로그 redact·내부 DB | TS02/TS22 비밀 |
| Denial of service | 메시지 폭주·생성 지수 탐색·코드 열거 | account/IP rate·frame cap·연결/queue 상한·bounded worker·용량 초과 입장 거절 | TS21/TS27 부하 |
| Elevation of privilege | migration 권한 악용·광고 script XSS·컨테이너 root | DML 계정·별도 migration·CSP·escape·non-root·최소 mount | TS20/TS28 복구 |

## 운영자 서비스 위협 경계 (예정)

[설계22](22-operator-service.md)의 사설 운영망·별도 운영자 인증/세션·최소 DB view/역할·감사 계약을 적용한다. 공개 경로/일반 게임 세션의 권한 상승은 TS20/31, Edge/게임→운영 API 및 DB 직접 연결·운영 서비스 중단은 TS28, 관리 DTO/로그의 secret·탈퇴/보존 경계는 TS29/35에서 실제 검증한다. 운영자 조회에서 정답·seed·credential의 노출과 임의 판정 변경을 차단한다. 현재 Compose의 실제 방어 경계와 운영망 목표는 [배포 설계](02-deployment-network.md)에서 확인한다.

#260 [설계23](23-operator-console.md)·[ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)의 운영자 콘솔 STRIDE 요약이다. 검증은 TS46~55가 담당한다.

| 위협 | 예 | 대응 |
|---|---|---|
| Spoofing | 탈취한 tailnet 기기, 위조된 운영 명령 | tailnet ACL + 패스키(UV, 기기 소유와 생체 인증·PIN, [ADR0114](../adr/0114-operator-passkey-only-sign-in.md)), ops envelope HMAC 서명·±30초 |
| Tampering | 감사 기록 수정·삭제, 결과 직접 변경 | 감사 INSERT/SELECT 전용 역할, 1년 지난 감사만 지우는 `SECURITY DEFINER` 함수(시각은 DB가 정함, [ADR0116](../adr/0116-operator-audit-and-passkey-retention.md)), 결과 수정 명령 없음(무효 종료만), `command_key` 멱등 |
| Repudiation | "그런 제재를 한 적 없다" | requested/succeeded 감사와 게임 receipt 대조·시작 시 보정 |
| Information disclosure | seed·보드·identity·IP 유출, 공개 origin 노출 | view·DTO에서 컬럼 제외, 공개 빌드 문자열 검사, 격리 중 이용자 조회 거절, `openid`만 |
| Denial of service | 운영 조회 폭주로 게임 지연, 대량 허위 신고 | ops listener 동시/크기/시간 상한, 운영자별 상한, 신고 하루 10건·중복 합침 |

#272에서 ops listener를 적용했다. 공개 주소와 다른 `ops` 망 별칭에만 bind하고, 서명·시각·요청 ID를 확인하며 동시 4개·2초·8KiB를 넘으면 바로 거절한다. 실시간 응답에는 보드·지뢰·seed·게이지·lie·초대 코드가 없고, 콘솔은 응답을 256KiB까지만 읽으며 redirect를 따라가지 않는다. 검증은 [#272 기록](../verification/272-ops-live-listener.md)에 있다.
| Elevation of privilege | 게임 세션으로 운영 API, moderator의 owner 동작 | 별도 세션·쿠키·키, 서버 `required_role`(ops-protocol 단일 원천), 민감 동작 5분 재인증, 마지막 owner 보호 |

## 인증·입력 한도 제안

HTTPS 동일 origin. WS handshake Origin exact match, 쿠키/epoch 검사; CORS는 다른 origin을 허용하지 않는다. 상태 변경 HTTP는 CSRF token+Origin 검사. 세션 토큰은 CSPRNG≥256bit, 쿠키 최대30일, 삭제 즉시 철회. account별1 active connection 제안, 재접속 시 이전 epoch 무효화.

WS8KiB/frame, 평균20cmd/s·burst40; OAuth start/callback·room join·daily replay는 각각 별도 작은 quota. IP 한도는 NAT 공유 사용자 고려, trusted proxy만 IP 해석, 원시 IP 지속 저장 없이 단기 rate key. 닉네임은 HTML escape·Unicode 길이 제한; sqlx query parameters only. injection 문자열을 SQL이나 로그 포맷으로 조립하지 않는다.

게임 HTTP API의 세션·계정별 초당 상한은 메모리 표 하나(`RequestRate`)를 경로마다 다른 값으로 쓴다(결과·데일리·내 정보·동의·이벤트는 초당 20회·마지막 요청 뒤 60초 보관, 신고는 초당 5회·현재 초만 보관). 표가 가득 차면 새 키를 받지 않고 기존 키를 밀어내지 않는다. 시계가 거꾸로 가면 거절한다. 오래된 키는 초가 바뀔 때 한 번만 정리해 요청마다 잠금 안에서 표 전체를 훑지 않는다. 로비·로그인 상한도 같은 방식으로 정리한다. API 응답의 `Cache-Control`·`Referrer-Policy: no-referrer`·`X-Content-Type-Options: nosniff`는 공통 함수 하나가 붙인다([#337](https://github.com/crystal23733/search-mine/issues/337)).

## 보안 응답 헤더

[ADR0115](../adr/0115-security-response-headers.md)·#335. 두 nginx가 `server` 블록에서 한 번씩 붙인다. location에는 `add_header`를 두지 않는다.

| 헤더 | 게임 (`deploy/nginx.conf`, 생성 `routes.conf`) | 운영자 콘솔 (`deploy/admin/admin-nginx.conf`) |
|---|---|---|
| CSP | 기존: 기본 `script-src 'self' 'wasm-unsafe-eval'`, Google 모드 광고 문서는 nonce·`strict-dynamic` | 기존: `default-src 'none'`, Trusted Types |
| `frame-ancestors`·`X-Frame-Options` | 기존: `'none'`·`DENY` | 기존: 같음 |
| `Strict-Transport-Security` | 공개 origin이 있는 빌드만 `max-age=31536000`. origin 없는 로컬·localhost에는 없음. `includeSubDomains`·`preload`는 도메인 확정 뒤 사용자 결정. Cloudflare HSTS는 끔 | `max-age=31536000`. 시험 fixture(localhost)는 보내지 않음 |
| `Cross-Origin-Opener-Policy` | `same-origin`. Google 모드 광고 문서(홈·규칙·동의 200)만 `same-origin-allow-popups` | `same-origin` |
| `Permissions-Policy` | 기기·센서·결제 13종 `()`. 클립보드 쓰기·광고·영상 기능은 기본값 | 같은 13종 `()` + `publickey-credentials-get`·`publickey-credentials-create`·`clipboard-write`를 `(self)` |
| `Referrer-Policy`·`nosniff` | 기존 | 기존 |

막는 기능 13종: `accelerometer`·`camera`·`display-capture`·`geolocation`·`gyroscope`·`hid`·`magnetometer`·`microphone`·`midi`·`payment`·`serial`·`usb`·`xr-spatial-tracking`. 새 브라우저 기능을 쓰거나 팝업으로 결과를 돌려받는 흐름을 만들면 이 표와 ADR0115를 먼저 고친다.

## 치트 한계

online 비밀 seed와 정답을 숨기고 상대 진행률만 공개한다. 동일 보드는 자기 풀이 정보를 상대가 알 수 있는 위험이 남아 사용자의 고정 규칙을 보존하며 이를 명시한다. 자동 솔버·화면 OCR·친구 간 답 공유를 완전히 방지할 수 없다. 입력 속도·지목 패턴은 조사 신호이고 단독 영구 제재 근거가 아니다. 로컬/공개 데일리는 순위 신뢰 수준을 표시한다.

공개 정답 전송 여부는 WebSocket JSON, HTML, WASM online 입력, network cache, DOM aria-label, 로그에서 검사한다. 온라인 DTO와 로컬 Board 직렬화를 분리한다. 단순 화면에서 숨기는 것으로 보안을 충족하지 않는다.

## Google 태그와 복원 데이터의 신뢰 경계

Google모드의 태그 사전 로드는 공개 홈/규칙/동의 관리에만 허용하고 광고 요청 pause와 구분한다. 태그 시작 뒤 보호 화면은 새 문서로 격리한다. 기존 Google 쿠키 읽기 가능성과 승인 예외는 [11 동의](11-ads-consent.md)를 따른다. 브라우저 TCF 선택은 서명된 인증 증명이 아니며 현재 세션의 명시 반영·CSRF/CAS와 저장 transaction 검증이 별도 권한 경계다.

과거 백업에는 삭제 전 개인정보·철회 전 세션이 남을 수 있다. 복원 대상은 quarantine을 유지하고 인증한 최신 원장·원본 writer 차단·삭제/세션 무효화·보존 정리 뒤에만 명시 재개한다. 원본 UUID 일치·최근 capture 시각만으로 최신 완전성을 증명하지 않는다. [16 운영](16-observability-ops.md)과 TS28/29/35를 따른다.

## 공급망과 운영

lockfile·보안 감사(cargo audit/yarn npm audit --all --recursive)·최소 CI permissions, PR에서 비밀값 접근 금지. secret은 gitignore+host 권한으로 관리, 유출시 commit 삭제만 하지 않고 토큰을 회전한다. 백업·DB 접근은 운영자만; Tunnel 토큰·DB 사용자 분리. 종속성 취약점 예외는 근거·기간·이슈를 명시하고 조용히 감사 실패를 무시하지 않는다.

#332에서 두 감사를 [로컬 검사](../workflow/git-workflow.md#github-actions-사용-중지)에 넣었다(Actions가 꺼진 동안 workflow에는 없다). 감사는 개발 의존성까지 본다. LAN 플레이테스트가 개발 서버를 내부망에 열기 때문이다(vite 8.3.2의 개발 서버 원격 실행 권고). 예외는 권고 ID 단위로 Rust `.cargo/audit.toml`, JS `.yarnrc.yml` `npmAuditIgnoreAdvisories`에 두고 근거·재검토 기한·후속 이슈를 주석으로 적는다. 판단 순서는 ① 실제 빌드나 배포물에 들어가는가 ② 취약한 기능을 쓰는가 ③ 공격자가 그 입력을 만들 수 있는가이다. 첫 예외는 빌드 때 저장소 파일만 읽는 JS 도구 12건이고 [#333](https://github.com/crystal23733/search-mine/issues/333)에서 2027-03-31까지 다시 본다. 기록은 [검증332](../verification/332-dependency-audit.md)에 있다.

#347부터 Rust 감사는 `cargo audit --deny warnings`로 관리 중단·unsound·철회 경고도 실패로 본다. 경고 예외도 같은 방식으로 `.cargo/audit.toml`에 둔다. 관리 중단된 chrono는 jiff로 바꿨다([ADR0117](../adr/0117-date-library-jiff.md)). chrono는 serde_with의 약한 선택 의존성으로 lockfile에만 남아 그 경고 하나를 예외로 두고, `cargo tree -i chrono --workspace --all-features --target all -e all`이 빈 출력인지로 빌드에 없음을 확인한다.

정책·지역 동의는 [11](11-ads-consent.md), 개인정보 보존은 [07](07-database.md)에 둔다. 위협 모델은 광고 공급자 추가·프로토콜 변경 때 갱신한다.

## OAuth 위협과 최소 개인정보

[17 인증 설계](17-auth-privacy.md)와 TS31~35를 적용한다. provider mix-up/state replay/login CSRF → 고정 issuer/callback·브라우저/intent 바인딩·1회 소비. ID token 위조 → JWKS/signature/iss/aud/nonce/expiry 검증. 계정 연결 탈취 → 양쪽 재인증·unique constraint·이메일 자동 합치기 금지. token/과잉 claim 유출 → whitelist·로그 redact·서버 교환·Apple CredentialVault 목적 제한. 비밀번호·이메일 회원가입 경로는 만들지 않는다.

#89의 정상 actor release/계정 철회 구분은 [ADR0040](../adr/0040-personal-result-web.md)을 따른다. 종료 코드1000은 재인증이나 권한 부여가 아니며 세션/계정 철회·교체·만료는 기존1008과 독립 결과 HTTP proof로 차단한다.
