# #349 운영체제별 실행 도구

FR17~19·NFR07/08·TS28/30/37~42/46. [망 분리 기준](../design/02-deployment-network.md)과 [운영자 콘솔](../design/23-operator-console.md)을 따른다.

## 확인할 시나리오

- 프로젝트 밖에서 시작 파일을 실행해도 저장소의 해당 환경과 서비스만 선택한다.
- 기본 게임과 운영자 시험은 별도 DB를 사용한다. 사설 LAN 지정은 게임 웹에만 적용한다. 모의 로그인 뒤 실제 게임 규칙과 시계로 대전한다.
- 배포 파일은 지정한 설정으로 명시한 서비스만 시작한다. 운영자와 게임의 서비스 종료가 서로 영향을 주지 않으며 공개 연결은 별도 선택이다.
- 오류 시 원인을 알려 주고 운영 파일의 내용은 출력하지 않는다. 정상 종료 후 시험 DB와 운영 데이터는 보존한다.

## 2026-12-28 로컬 검증

- `python3 tests/launch/test_launch.py`는 구현 전에 실행 파일 누락으로 실패했다. 구현 후 macOS와 Linux Python 컨테이너에서 각각 5개를 통과했다. Windows 파일은 존재와 내용을 검토했다.
- macOS에서 `tests/launch/start.command game --port 8445`로 PostgreSQL 18, API, HTTPS 웹을 시작했다. Playwright 브라우저 컨텍스트 4개에서 각 제공자의 모의 로그인, 공개 방 탐색, 준비, WebSocket 4개 연결, 실제 카운트다운, 16×16 경기 시작과 퇴장을 확인했다. 수동 웹의 `/__fixture/ready`는 404였다. 기존 자동 시험 API는 고정 시각 1800000000을 반환했다.
- 같은 Mac에서 `tests/launch/start.sh admin`으로 운영자 초대, 가상 패스키 등록, 로그아웃과 재로그인을 확인했다. Ctrl+C와 각 `stop-db`로 종료했다.
- 임시 Docker 프로젝트와 검증용 이미지로 게임·공개·운영자 Compose 설정을 검사했다. 게임 기동과 상태 조회, 운영자 DB 준비, 게임 서버 정지와 나머지 서비스 정지, 임시 프로젝트 정리를 확인했다. 실행 중 `finish` 거절은 단위 검사로 확인했다.
- Rust fmt·clippy·워크스페이스 테스트, Yarn 타입·린트·포맷·WASM·운영자 빌드, 배포 단위 검사 55개, 문서와 Mermaid 검사를 통과했다.
- Windows 실행, Linux 호스트 전체 기동, Finder 더블클릭, 다른 기기의 Wi-Fi 접속, 실제 OAuth·Cloudflare Tunnel·Tailscale 연결은 미검증이다.
