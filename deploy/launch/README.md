# 배포망 실행

운영 호스트에서 Python 3.10 이상과 Docker Compose를 준비합니다. 설정 파일은 저장소 밖에 둡니다. 설치 전 [게임 스택](../../docs/workflow/container-deployment.md)과 [운영자 콘솔](../../docs/workflow/operator-console.md)의 파일 권한, 이미지, 사설망 설정을 확인하세요.

| OS | 시작 파일 | 명령 예시 |
|---|---|---|
| Mac | `start.command` | `./deploy/launch/start.command game status` |
| Linux | `start.sh` | `./deploy/launch/start.sh game status` |
| Windows | `start.cmd` | `.\deploy\launch\start.cmd game status --env-dir "C:\secure\liar"` |

인수 없이 실행하면 서비스와 작업을 선택합니다. Mac과 Linux의 기본 설정 폴더는 `/secure/liar`입니다. 다른 경로는 `--env-dir` 또는 `LIAR_CONFIG_DIR`에 절대 경로로 지정합니다. Windows에서 경로를 생략하면 입력을 요청합니다.

| 서비스 | 필요한 설정 | 실행 범위 |
|---|---|---|
| `game` | `runtime.env` | PostgreSQL, migration, 권한 설정, 게임 서버와 웹 |
| `public` | `runtime.env`, `providers.yml` | 같은 게임 스택과 OAuth 설정, Cloudflare Tunnel |
| `admin` | `admin.env` | 게임 스택의 내부망에 붙는 운영자 API와 웹, Tailscale Serve |

게임 프로젝트에 맞는 명령을 골라 기동·로그·종료까지 같은 서비스 이름을 사용합니다. 설정 예시는 [게임](../.env.example), [OAuth](../providers.example.yml), [운영자](../admin/.env.example)입니다. 실제 비밀은 호스트의 보호된 파일로 관리합니다.

## 게임

첫 설치 시 이미지를 준비하고 검토합니다. `build`는 이미지를 빌드합니다. `start`는 Compose 구성을 검증한 뒤 준비된 이미지로 실행합니다. 공개 정책과 광고가 들어간 웹 이미지는 [출시 절차](../../docs/workflow/launch-checklist.md)를 따릅니다.

```sh
./deploy/launch/start.sh game build
./deploy/launch/start.sh game start
./deploy/launch/start.sh game status
./deploy/launch/start.sh game logs
```

공개 도메인과 Tunnel, 제공자 설정을 완료했다면 `public start`를 명시적으로 실행합니다. 기본 `game start`는 외부 연결을 열지 않습니다. `logs`는 최근 100줄과 이후 출력을 보여 줍니다. Ctrl+C는 로그 보기만 종료합니다.

## 운영자

게임 스택을 먼저 시작합니다. 초기 설치 또는 DB 권한 변경 시 `setup`을 실행합니다. `bootstrap`은 최초 owner의 일회용 초대 코드를 출력합니다. Tailscale에 승인된 기기에서 코드를 입력하고 패스키를 등록합니다.

```sh
./deploy/launch/start.sh admin build
./deploy/launch/start.sh admin setup
./deploy/launch/start.sh admin start
./deploy/launch/start.sh admin bootstrap
./deploy/launch/start.sh admin status
```

## 종료

운영자만 종료하려면 `admin stop`을 사용합니다. 전체를 닫을 때는 운영자 종료 뒤 게임 서버를 먼저 정지합니다. 서버의 경기 저장과 정상 종료 기록을 확인한 뒤 `finish`로 나머지를 정지합니다. 서버가 실행 중이면 `finish`가 거절됩니다. Compose의 종료 유예와 DB 볼륨을 유지합니다.

```sh
./deploy/launch/start.sh admin stop
./deploy/launch/start.sh game stop
./deploy/launch/start.sh game logs
./deploy/launch/start.sh game finish
```

공개 스택에는 위의 `game` 대신 `public`을 사용합니다. [테스트망 안내](../../tests/launch/README.md)
