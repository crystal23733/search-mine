# 테스트망 실행

먼저 Docker Desktop 또는 Docker Engine과 Compose를 실행합니다. Python 3.10 이상, Node.js 24.15 이상, Yarn 4, Rust stable, wasm32 대상과 wasm-bindgen CLI가 필요합니다. 최초 설치는 [개발 환경](../../README.md#개발-실행)을 따릅니다. 저장소 루트에서 `yarn install --immutable`로 패키지를 준비합니다.

| OS | 실행 파일 | 터미널에서 게임 실행 |
|---|---|---|
| Mac | Finder에서 `start.command` 더블클릭 | `./tests/launch/start.command game` |
| Linux | 터미널에서 `start.sh` 실행 | `./tests/launch/start.sh game` |
| Windows | 탐색기에서 `start.cmd` 더블클릭 | `.\tests\launch\start.cmd game` |

인수 없이 열면 `game` 또는 `admin`을 선택합니다. 게임은 HTTPS 포트도 선택할 수 있습니다. 아래는 Linux 예시입니다. 다른 OS에서는 표의 실행 파일로 바꿉니다.

## 게임

```sh
./tests/launch/start.sh game --port 8445
```

포트를 생략하면 8443입니다. 실행 창에 표시된 주소를 열고 로그인 제공자를 선택하세요. 화면에 **내부망 테스트 · 모의 로그인**이 표시됩니다. 각 브라우저에서 닉네임을 등록하고 다인전 방을 만든 뒤 준비와 시작을 누릅니다. 별도 브라우저 프로필을 쓰면 같은 PC에서도 참가자를 나눌 수 있습니다.

게임은 PostgreSQL을 Docker에서 실행합니다. Rust API와 Vite 웹은 호스트에서 실행합니다. API는 `127.0.0.1:3001`, 게임 DB는 `127.0.0.1:54330`입니다. 웹의 `/api/`와 WebSocket은 같은 HTTPS 주소를 사용합니다. 시험 키와 웹 빌드는 Git에서 제외한 `.tmp/playtest/`에 저장됩니다. 기본 localhost 인증서는 저장소의 시험 전용 인증서입니다.

## 같은 Wi-Fi에서 접속

서버의 사설 IPv4와 테스트용 DNS 이름을 정합니다. 아래 값은 예시입니다. 기존 사설 인증서가 있다면 발급 단계를 생략합니다. `mkcert`를 사용하는 경우 서버에서 인증서를 만들고 참가 기기에 공개 CA만 등록합니다. 개인 키는 서버에 둡니다.

```sh
mkcert -cert-file "$HOME/game.pem" -key-file "$HOME/game-key.pem" game.local
./tests/launch/start.sh game --host 192.168.1.50 --name game.local --cert "$HOME/game.pem" --key "$HOME/game-key.pem"
```

Windows PowerShell 예시입니다.

```powershell
mkcert -cert-file "$HOME\game.pem" -key-file "$HOME\game-key.pem" game.local
.\tests\launch\start.cmd game --host 192.168.1.50 --name game.local --cert "$HOME\game.pem" --key "$HOME\game-key.pem"
```

각 기기에서 `game.local`이 서버 IP로 해석되는지 확인한 뒤 `https://game.local:8443/ko/`를 엽니다. 웹만 지정한 주소에 바인딩합니다. 호스트 이름은 인증서의 DNS 이름과 일치해야 합니다. 운영자 화면은 서버에서만 열 수 있습니다.

## 운영자 시험

```sh
./tests/launch/start.sh admin
```

다른 터미널에서 아래 명령으로 최초 운영자 초대 코드를 발급합니다. Windows PowerShell에서는 `curl.exe`를 사용합니다.

```sh
curl -k -X POST https://localhost:8444/__fixture/bootstrap
```

[운영자 화면](https://localhost:8444/)에서 **초대 코드로 등록**을 누르고 패스키를 만듭니다. 운영자 시험은 별도 DB `127.0.0.1:54329`에 임시 데이터를 준비하고 게임 서버 대역을 사용합니다. LAN 경기 기록은 이 화면에 표시되지 않습니다. 이 DB는 기존 자동 시험과 공유하므로 해당 검사를 끝낸 뒤 정지하세요.

## 로그와 종료

실행 창에 웹과 API 로그가 표시됩니다. `status`는 지정한 주소의 포트 사용 여부와 DB 상태를 보여 줍니다. `logs`는 PostgreSQL 로그를 따라갑니다. 실행 창에서 Ctrl+C를 누르면 웹과 API가 종료됩니다. DB까지 정지하려면 해당 서비스의 `stop-db`를 실행합니다. 게임 볼륨은 보존됩니다.

```sh
./tests/launch/start.sh game status --port 8445
./tests/launch/start.sh game logs
./tests/launch/start.sh game stop-db
./tests/launch/start.sh admin stop-db
```

프로젝트의 자동 브라우저 시험과 수동 게임은 API 포트 3001을 공유합니다. 다른 프로젝트가 8443을 쓰는 경우에는 게임 웹만 8445로 바꿀 수 있습니다. [운영 배포 안내](../../deploy/launch/README.md)
