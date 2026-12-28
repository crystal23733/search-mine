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

이 Mac처럼 8443이 이미 사용 중이면 위 실행 명령에 `--port 8445`를 추가하고 `https://game.local:8445/ko/`를 엽니다. Mac에서는 `start.sh` 대신 `start.command`를 사용할 수 있습니다.

## LAN 방화벽 설정

같은 컴퓨터에서 `localhost`로 시험할 때는 방화벽 변경이 필요 없습니다. 다른 기기에서 접속할 때는 게임 호스트에서만 수신을 허용합니다. 아래 예시는 서버가 `192.168.1.50`, 참가 기기가 `192.168.1.60`인 경우입니다. 실제 주소와 포트로 바꾸세요.

- 다인전은 TCP 8443 또는 `--port`로 지정한 포트 하나를 사용합니다. API와 WebSocket도 이 주소를 사용합니다. 연습용 HTTP 웹만 시험하면 TCP 5173을 사용합니다.
- 참가 기기가 여러 대라면 각 IP에 대해 허용합니다. 신뢰하는 테스트망 전체를 허용하려면 실제 서브넷을 확인하고 참가 기기 IP 대신 해당 CIDR을 사용합니다.
- 운영자 8444, API 3001·3003, DB 54329·54330은 로컬에 둡니다. 공유기 포트포워딩이나 방화벽 전체 해제는 필요 없습니다. 배포망은 별도 [운영 절차](../../deploy/launch/README.md)를 따릅니다.

### macOS

1. **시스템 설정 → 네트워크 → 방화벽 → 옵션**에서 상태를 확인합니다. 방화벽을 사용 중이면 LAN 명령으로 게임을 시작하고 Node.js의 수신 연결 요청을 허용합니다.
2. 요청이 뜨지 않으면 터미널에서 `node -p 'process.execPath'`로 실행 파일을 찾습니다. 방화벽 옵션의 **+**를 누르고 파일 선택 창에서 ⌘⇧G로 해당 경로를 입력한 뒤 Node의 수신 연결을 허용합니다. 실행 파일은 게임을 시작한 Node와 같아야 합니다.
3. macOS 기본 방화벽은 앱 단위로 허용하며 같은 Node 실행 파일을 쓰는 다른 서비스에도 적용될 수 있습니다. 시험 후 게임을 종료하고 이번에 추가한 항목만 **−**로 제거합니다. 기존 항목을 변경했다면 원래 상태로 되돌립니다. [Apple 방화벽 설정](https://support.apple.com/ko-kr/guide/mac-help/mh11783/27/mac/27)

### Linux

현재 사용하는 방화벽 하나만 선택합니다. 활성 상태와 기존 규칙을 확인하고 이미 허용된 경우 추가 작업을 생략합니다.

**Ubuntu 등 UFW 사용 환경**에서 다음 명령으로 허용하고 확인합니다.

```sh
sudo ufw status verbose
sudo ufw allow from 192.168.1.60 to 192.168.1.50 port 8443 proto tcp
sudo ufw status numbered
```

시험이 끝나면 이번에 추가한 규칙을 해제합니다.

```sh
sudo ufw delete allow from 192.168.1.60 to 192.168.1.50 port 8443 proto tcp
```

[Ubuntu UFW 매뉴얼](https://manpages.ubuntu.com/manpages/noble/en/man8/ufw.8.html)

**Fedora 등 firewalld 사용 환경**에서는 Wi-Fi 인터페이스의 활성 영역 이름을 확인하고 아래 `home`을 그 이름으로 바꿉니다. 규칙은 현재 실행 중인 방화벽에만 적용됩니다.

```sh
sudo firewall-cmd --get-active-zones
zone=home
rule='rule family="ipv4" source address="192.168.1.60" destination address="192.168.1.50" port port="8443" protocol="tcp" accept'
sudo firewall-cmd --zone="$zone" --add-rich-rule="$rule"
sudo firewall-cmd --zone="$zone" --query-rich-rule="$rule"
```

시험이 끝나면 같은 터미널에서 이번에 추가한 규칙을 해제합니다.

```sh
sudo firewall-cmd --zone="$zone" --remove-rich-rule="$rule"
```

[firewall-cmd](https://firewalld.org/documentation/man-pages/firewall-cmd.html) · [규칙 문법](https://firewalld.org/documentation/man-pages/firewalld.richlanguage.html)

### Windows

관리자 PowerShell에서 `Get-NetConnectionProfile`로 Wi-Fi가 신뢰하는 개인 네트워크(`Private`)인지 확인합니다. 개인 네트워크에서만 적용하는 규칙입니다. 다른 기기를 추가할 때는 규칙 이름을 구분하세요.

```powershell
New-NetFirewallRule -Name LiarLanGame -DisplayName "Liar Minesweeper LAN" -Direction Inbound -Action Allow -Profile Private -Protocol TCP -LocalAddress 192.168.1.50 -LocalPort 8443 -RemoteAddress 192.168.1.60
Get-NetFirewallRule -Name LiarLanGame | Get-NetFirewallPortFilter
```

시험이 끝나면 이번에 만든 규칙만 삭제합니다.

```powershell
Remove-NetFirewallRule -Name LiarLanGame
```

[Microsoft 수신 규칙 추가](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule) · [규칙 삭제](https://learn.microsoft.com/en-us/powershell/module/netsecurity/remove-netfirewallrule)

### 연결 확인

참가 기기에서 게임 주소를 엽니다. 연결이 안 되면 서버 실행 창의 주소와 포트를 확인하고, 참가 기기의 DNS가 해당 사설 IP를 가리키는지 확인하세요. 게스트 Wi-Fi의 기기 간 통신 차단도 확인합니다. 인증서 오류가 보이면 서버까지 연결된 상태이므로 인증서의 호스트 이름과 참가 기기의 공개 CA 신뢰 설정을 확인합니다.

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
