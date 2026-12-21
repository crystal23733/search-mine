# #264 운영자 인증·역할·감사 서버

[설계23](../design/23-operator-console.md)과 [ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)의 P1 가운데 서버 부분이다. 화면은 #265, 배포와 사설망은 #266에서 만든다. **아직 실행 중인 서비스에 연결된 것은 없다.**

## 만든 것

| 위치 | 역할 |
|---|---|
| `crates/ops-protocol` | 역할과 권한 규칙의 단일 원천. 재인증이 필요한 권한도 여기서 정한다 |
| `crates/admin-protocol` → `packages/admin-protocol` | 운영자 HTTP DTO와 생성 TypeScript |
| `crates/admin-server` | 운영자 API와 `bootstrap_owner` 호스트 도구. `domain`(규칙) → `application`(유스케이스) → `ports` ← `infra`(PostgreSQL·Google·WebAuthn), `http` |
| `migrations/202612210001_operator_admin.sql` | `ops_admin` schema 7개 테이블 |
| `deploy/admin/admin-grants.sql` | 운영자 서비스 전용 DB 역할 `liar_admin_auth`의 최소 권한 |

## 실제로 확인한 것

통합 시험은 시험마다 새 PostgreSQL 18 데이터베이스를 만들고, 앱을 **운영과 같은 제한 역할**로 접속시켜 HTTP로 실행한다. 패스키는 소프트웨어 authenticator, Google은 시험용 RSA 키를 쓰는 로컬 제공자다.

| 시나리오 | 확인 내용 |
|---|---|
| TS46 로그인 | `__Host-`·Secure·HttpOnly·SameSite Strict 쿠키, 토큰 원문 미저장. 미등록 계정과 비활성 운영자에게 같은 응답을 주고 감사에 신원·digest를 남기지 않음. 다른 서명·다른 브라우저·재사용한 state/challenge·5분 경과·다른 Origin·헤더 누락·게임 쿠키·중복 쿠키 거절. 유휴 30분과 절대 12시간, 자동 새로고침은 유휴 시간을 늘리지 않음. 10분 10회 제한 |
| TS47 초대·역할 | 활성 owner가 없을 때만 bootstrap 코드 발급, 새 코드가 이전 코드를 무효화. 초대 1회 사용·만료·발급자 비활성 시 무효, 같은 Google 계정의 두 번째 등록 거절. 3역할 × 11개 API 허용/거절이 표와 일치하고 역할 거절이 모두 감사됨. 6분 전 재인증은 거절. 역할 변경 즉시 세션 철회, revision 충돌, 마지막 owner 보호, 두 owner가 동시에 서로를 강등해도 1명은 남음 |
| TS55 경계 | `liar_app`의 `ops_admin` 접근, `liar_admin_auth`의 게임 테이블 접근, 감사 수정·삭제·TRUNCATE가 모두 권한 오류. 운영자 서버가 `core`·`server`·공개 `protocol`에 의존하지 않음. 변경과 감사가 한 transaction |
| Google 검증 | `openid`만 요청, 서명·iss·aud·nonce·exp·iat·azp·알고리즘 확인, 키 캐시와 분당 1회 갱신, 장애와 거절 구분 |
| 실행 파일 | 파일 secret만 읽고 잘못된 설정은 값 없이 이름만 알림. SIGTERM 정상 종료. bootstrap 도구가 출력한 코드로 실제 등록 |

규칙을 일부러 깨뜨린 25개 변형으로 시험이 실제로 실패하는지 확인했다. 처음에 잡지 못한 2개(동시 강등, 중복 쿠키)는 시험을 고쳐 잡았다. 로컬 라인 커버리지는 규칙 98.9%, 운영자 서비스 전체 94.7%이고 CI가 95%/80% 기준을 검사한다.

새 의존성을 추가하면서 공유 crate(sqlx 0.9.1, tokio 1.55, serde 1.0.230 등)가 호환 범위 안에서 올라갔다. 기존 게임 서버 실DB 시험 236개와 workspace 시험을 다시 실행해 통과했다.

## 남은 것

- 화면과 실제 브라우저 확인은 #265, 컨테이너·망·Tailscale·백업/복구 호환은 #266이다. 백업에는 운영자 세션도 들어가므로 복구 뒤 세션을 철회하는 절차를 #266에서 만든다.
- 로그인 상한은 운영자 nginx가 덮어쓰는 `X-Real-IP`를 기준으로 한다. nginx 없이 직접 노출하면 이 값은 믿을 수 없다.
- 비활성화한 운영자를 다시 활성화하는 기능은 설계에 없다. 같은 Google 계정은 다시 초대해도 등록되지 않는다.
- 실제 Google 등록과 실제 기기의 패스키는 확인하지 않았다(P6).
