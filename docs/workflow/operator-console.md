# 운영자 콘솔 설치와 운영

[설계23](../design/23-operator-console.md)의 운영자 콘솔을 게임과 따로 설치하고 운영하는 절차다. 콘솔은 Tailscale 사설망에서만 열리고 인터넷에는 공개하지 않는다. 게임 서비스 설치는 [컨테이너 배포](container-deployment.md)를 먼저 끝낸다.

> 실제 Tailscale 계정, Google 등록, 실제 기기의 패스키는 아직 확인하지 않았다(P6). 자동 시험이 확인한 범위는 [#266 검증](../verification/266-operator-deployment.md)에 있다.

## 1. 사용자가 직접 준비할 것

### Tailscale

1. [Tailscale](https://login.tailscale.com) 계정을 만들고 운영자 기기에 앱을 설치해 로그인한다.
2. 관리 화면 DNS에서 **MagicDNS**와 **HTTPS Certificates**를 켠다. HTTPS 인증서를 쓰면 `liar-admin.<tailnet>.ts.net` 이름이 공개 인증서 기록에 남는다. 접속은 여전히 사설망에서만 된다.
3. Access controls에 [정책 예시](../../deploy/admin/tailscale-acl.example.hujson)를 합친다. **모든 기기끼리 허용하는 기본 규칙(`"*"`)을 지워야** 제한이 생긴다. `funnel` 속성은 넣지 않는다.
4. Device management에서 새 기기 승인과 키 만료를 켠다.
5. Keys에서 auth key를 하나 만든다. Tags에 `tag:liar-admin`, Reusable은 끄고 만료는 짧게 둔다.

### Google

게임 로그인과 **다른** OAuth 클라이언트를 만든다. 종류는 웹 애플리케이션, 승인된 리디렉션 URI는 아래 하나다. 권한은 `openid`만 쓴다.

```text
https://liar-admin.<tailnet>.ts.net/api/auth/google/callback
```

Google이 `ts.net` 주소를 받아 주지 않으면 여기서 멈추고 알려 준다. 로그인 방식을 다시 정해야 한다([설계23 열린 질문](../design/23-operator-console.md#열린-질문)).

## 2. 비밀 파일

저장소 밖에 0700 디렉터리 두 개를 만든다. 값은 채팅·이슈·명령줄·환경 파일에 넣지 않는다.

`LIAR_ADMIN_SECRETS_DIR`

| 파일 | 내용 | 읽는 UID |
|---|---|---|
| `admin_db_password` | 새로 만든 긴 무작위 암호. 게임 DB 암호와 다르게 한다 | 70 (postgres) |
| `admin_database_url` | `postgres://liar_admin_auth:<URL 인코딩한 위 암호>@postgres:5432/liar` | 10001 |
| `admin_read_db_password` | 게임 데이터 조회 전용 계정의 암호. 위 암호와 다르게 새로 만든다 | 70 (postgres) |
| `admin_read_database_url` | `postgres://liar_admin_read:<URL 인코딩한 위 암호>@postgres:5432/liar` | 10001 |
| `admin_digest_keys` | `{"current":1,"keys":[{"version":1,"key":"<32바이트 base64url, = 없이>"}]}` | 10001 |
| `admin_google_client_secret` | Google 클라이언트 보안 비밀번호 | 10001 |
| `tailscale_authkey` | 위에서 만든 auth key | 10001 |

`LIAR_TAILSCALE_STATE_DIR`은 이 콘솔의 Tailscale 신분이 저장되는 곳이다. 소유자 UID 10001, 권한 0700으로 만든다. 지우면 새 기기로 다시 등록해야 한다.

무작위 값은 이렇게 만들 수 있다. 파일로 바로 저장하고 화면에 띄우지 않는다.

```sh
umask 077
python3 -c "import secrets; print(secrets.token_urlsafe(32), end='')" > admin_db_password
python3 -c "import secrets; print(secrets.token_urlsafe(32), end='')" > admin_read_db_password
python3 -c "import base64,json,secrets; print(json.dumps({'current':1,'keys':[{'version':1,'key':base64.urlsafe_b64encode(secrets.token_bytes(32)).decode().rstrip('=')}]}), end='')" > admin_digest_keys
```

**`admin_digest_keys`를 잃어버리면 모든 운영자가 로그인할 수 없다.** 데이터베이스 백업에는 들어 있지 않으므로 따로 안전하게 보관한다.

`LIAR_SECRETS_DIR`(게임 비밀 폴더)에는 실시간 현황용 `ops_keys`를 하나 더 만든다. 게임 서버와 콘솔이 같은 파일을 읽어 요청에 서명하고 확인한다. 둘 다 UID 10001이다.

```sh
cd <게임 비밀 폴더> && umask 077
python3 -c "import base64,json,secrets; print(json.dumps({'current':1,'keys':[{'version':1,'key':base64.urlsafe_b64encode(secrets.token_bytes(32)).decode().rstrip('=')}]}), end='')" > ops_keys
```

이 파일이 없으면 게임 스택이 시작되지 않는다. 잃어버려도 새로 만들고 두 스택을 다시 시작하면 된다(저장된 데이터와 무관하다).

## 3. 설치

`deploy/admin/.env.example`을 저장소 밖으로 복사해 채운다. 아래에서는 `/secure/liar/admin.env`라고 부른다. `admin`은 긴 명령을 줄인 것이라 새 터미널을 열면 1)의 첫 줄을 다시 입력한다.

```sh
# 0) 게임 스택을 최신 버전으로 올린다. 운영자용 표와 DB 전용 망이 여기서 만들어진다.
#    PostgreSQL 컨테이너가 다시 만들어지므로 진행 중인 게임이 없을 때 한다(데이터는 유지된다).
docker compose --env-file /secure/liar/runtime.env -f deploy/compose.yml up -d --wait

# 1) 운영자 이미지
admin() { docker compose --env-file /secure/liar/admin.env -f deploy/admin/admin.compose.yml "$@"; }
admin build --pull

# 2) 운영자 전용 DB 계정 두 개: 운영자 자신의 기록용과 게임 데이터 조회용 (여러 번 실행해도 된다)
admin run --rm db-setup

# 3) 콘솔을 사설망에 연결해 시작한다
admin --profile tailnet up -d --wait

# 4) 최초 관리자 코드. 30분 동안 한 번만 쓸 수 있고 활성 관리자가 생기면 더는 나오지 않는다.
admin run --rm bootstrap-owner
```

4)의 코드를 `https://liar-admin.<tailnet>.ts.net`의 "초대 코드로 등록"에 입력하고 Google 로그인과 패스키 등록을 마친다. **패스키는 바로 하나 더 등록한다.** 하나뿐인 패스키를 잃으면 로그인할 수 없다.

### 설치 뒤 확인

- 운영자가 아닌 기기(모바일 데이터, tailnet에 없는 PC)에서 주소가 열리지 않는다.
- `admin ps`에 공개 포트(`0.0.0.0:...->`)가 하나도 없다.
- `admin exec tailscale tailscale --socket=/tmp/tailscaled.sock funnel status`에 Funnel이 켜진 항목이 없다.
- `admin stop` 뒤에도 게임이 계속된다.
- 대시보드의 실시간 현황에 관측 시각이 보인다. 게임 스택을 멈추면 "응답 없음"과 마지막 관측 시각만 남고 옛 숫자는 사라진다.

## 4. 운영자 추가와 제거

- 추가: Tailscale의 `group:liar-operators`에 넣고, 콘솔의 "운영자 초대"에서 역할을 정해 코드를 직접 전달한다. 코드는 24시간 동안 한 번만 쓸 수 있다.
- 제거: 콘솔에서 비활성화하면 세션이 즉시 끝난다. **Tailscale 그룹에서도 함께 뺀다.** 두 곳 중 하나만 하면 다른 하나가 남는다.
- 비활성화한 사람을 되돌리려면 새 초대 코드를 보낸다. 같은 Google 계정으로 등록하면 같은 운영자 기록이 초대한 역할로 돌아오고, 예전 패스키는 모두 지워져 새로 등록한 패스키만 쓴다. Tailscale 그룹에도 다시 넣는다.

관리자가 패스키를 모두 잃으면 다른 관리자가 그 계정을 비활성화한 뒤 새 초대 코드를 보낸다. 같은 Google 계정으로 등록하면 잃은 패스키는 지워지고 새 패스키로 돌아온다. 관리자가 한 명뿐이면 `bootstrap-owner`도 거절하므로 관리자는 두 명 이상을 권한다.

## 5. 업데이트와 되돌리기

```sh
admin build --pull && admin --profile tailnet up -d --wait
```

콘솔만 다시 시작하며 게임 연결은 끊기지 않는다. DB 변경이 있는 버전은 0)의 게임 스택을 먼저 올리고 **`admin run --rm db-setup`을 다시 실행한다.** 새로 생긴 조회 view의 권한은 이 단계에서만 주어지므로, 건너뛰면 해당 화면이 오류를 낸다. 되돌릴 때는 이전 이미지를 `LIAR_ADMIN_SERVER_IMAGE`/`LIAR_ADMIN_WEB_IMAGE`에 지정한다. 운영자 콘솔을 잠시 닫으려면 `admin --profile tailnet stop`만 하면 된다.

## 6. 비밀값 교체

| 대상 | 방법 |
|---|---|
| DB 암호 | 계정마다 암호와 URL 두 파일을 함께 바꾸고 `run --rm db-setup` → `up -d --force-recreate admin-server` |
| Google 비밀 | Google에서 새 값을 추가하고 파일을 바꿔 `admin-server`를 다시 만든 뒤 옛 값을 지운다 |
| ops 키 | 새 version을 `ops_keys`에 **추가** → 게임 server와 admin-server 재생성 → `current`를 새 version으로 → 다시 재생성 → 옛 키 삭제 → 재생성. 순서를 지키면 실시간 현황이 끊기지 않는다 |
| digest 키 | 새 version을 `keys`에 **추가**하고 `current`를 바꾼다. 각 운영자가 다음 로그인 때 새 키로 옮겨진다. 모두 옮기기 전에 옛 키를 지우면 그 사람은 로그인할 수 없다 |
| Tailscale | 관리 화면에서 기기를 지우고 상태 디렉터리를 비운 뒤 새 auth key로 시작한다 |

## 7. 백업과 복구

게임 [암호화 백업](encrypted-backups.md)에 운영자 계정·패스키·감사 기록이 함께 들어간다. 로그인 세션, 진행 중인 로그인, 초대 코드는 백업하지 않는다. 그래서 복구한 뒤에는 모두 다시 로그인해야 한다.

복구할 때 지킬 순서:

1. 콘솔을 끈 채로 복구한다: `admin --profile tailnet stop`
2. 게임 [복구 절차](recovery-quarantine.md)를 마친다.
3. 권한은 백업에 들어가지 않으므로 `admin run --rm db-setup`을 다시 실행한다.
4. **백업 이후에 비활성화했거나 역할을 낮춘 운영자는 예전 상태로 돌아온다.** Tailscale 그룹에 그 사람이 없는지 먼저 확인하고 콘솔을 켠 다음, 관리자가 운영자 목록을 다시 정리한다.
5. 백업 이후의 감사 기록은 남지 않는다. 필요하면 별도로 적어 둔다.
6. 게임 복구 절차가 끝나기 전에는 콘솔의 이용자·매치·데일리 조회가 "복구 확인 중"으로 닫혀 있다. 대시보드는 열리지만 최근 활동 수는 표시하지 않는다.
