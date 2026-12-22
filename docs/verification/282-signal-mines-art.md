# #282 SIGNAL MINES 그래픽 구현 검증

- 선행: #249·#280 CLOSED, PR281 설계 병합. FR03/04/05/08/09/11/17/18·NFR02/03/06/08·TS56/57/58. [설계24](../design/24-signal-mines-art.md), [ADR0113](../adr/0113-signal-mines-art.md).
- 사용자 제공 2026-12-22 SIGNAL_MINES 원본의 실제 18개 정적 atlas 및 18개 FX frame 좌표·alpha 확인, 원본 리사이즈 픽셀 일치, 실제 시트 3종과 분리 프레임 일치. 원본은 사용자 보관, 파생품만 버전 관리. 제작 출처는 사용자가 전달한 이미지 생성 팩이며 모델 및 라이선스 상세는 전달되지 않았다. 사용자가 제공하고 적용 승인한 에셋을 사용한다.

## 재현 및 파일

`python3 scripts/prepare-signal-art.py <SIGNAL_MINES 원본 폴더>` (Pillow가 설치된 편집 환경)로 표준 크기 WebP를 생성한다. 원본 PNG는 수정하지 않는다. 배포 이미지23개 총 922,404 bytes(원본 약43MiB), 보드4개+FX3개 합계235,022 bytes. `tile-selected`/`tile-jammed`는 공개 선택/기절용, 깃발은 노란색 표지핀 한 종. 방어 능력/플레이어 역할·다른 색 깃발의 기능은 도입하지 않는다.

## 코드 검토

- BoardRenderer 표시 port, Pixi `Sprite` 공유 texture/dirty render/static 고대비, DOM fallback/기존 입력 유지. 투명 alpha와 숫자 가독성, 마스코트·오리지널 키아트·경기 프레임·HUD 및 결과 일러스트.
- 공개 셀 효과는 최초/동일 snapshot 없음, 지뢰/열기/표지핀·성공 지목의 숫자 교정만 트리거. 실제 거짓 숫자나 공격 수신 신호를 사용하지 않는다. 자기 공격은 local/1:1/다인 각각 accepted ACK와 명령 identity, duplicate/replayed 제외. 모션 축소·고대비·페이지 수명에 따라 정적 상태. 지뢰/지목 등판의 값 갱신 즉시, 효과는 포인터를 가리지 않는다.
- 기존 DOM mode 텍스트의 실제 client rect 검사에서 시각 아이콘 때문에 실패가 발생했다. CSS 가상 요소로 아이콘을 분리하여 텍스트/44px 이상 터치 계약을 유지. Docker 최초 smoke에서 새 아트 경로가 nginx 404로 SW 활성화 실패 → 제한적인 공개 정적 위치와 no-cache·404/no-store 계약을 추가하고 실제 HTTP WebP 및 캐시 검사를 작성했다.
- PC 우측/모바일 보드 상단 공격 단일 컨트롤, 모바일 시간·공개 진행률과 게이지 요약, 상세 요약은 접근 가능. 기존 오프라인 정적 문서와 게임 광고0, 관리자 token/번들 독립성 유지.

## 검증

- Red: Pixi texture 선택/에셋 실패, 공개 셀 효과, 로컬/1:1/다인 applied 공격 ACK 관련 테스트 실패 실행 확인. Green: 관련 테스트 통과 후 전체 웹 493개 및 운영자 웹83개 통과 (웹 line 87.06%, 운영자 95.53%). Typecheck, lint, format, token check, WASM build, 공개 및 운영자 build와 분리 검사 통과.
- 브라우저: 별도 5183/4183 포트에서 PC/모바일/오프라인 관련 54/54 통과. 이후 최종 CSS·HUD 아이콘 보완 후 실제 그래픽 4/4 및 성능2/2 재검증, 최종 공개 웹493/493·운영자83/83·형식/타입/lint·문서314/58·Mermaid74/0 통과. 제품 빌드의 23 WebP 모두 precache 포함. 별도 실제 PG54349/HTTPS 시험 fixture의 1440px·390px 1:1 및 4인 무작위 공격/순위/재대결 3/3 통과.
- Docker smoke `python3 deploy/tests/smoke.py --browser` PASS, 새 WebP HTTP 검증·실제 Chromium/PWA·합성 Google 설정・실제 WS/SIGTERM·독립망/시험 컨테이너 정리 확인. 마지막 결과는 nginx 변경 및 직전 UI 빌드에서 실행했고 이후 CSS 비활성 버튼/전환과 반사 통계 아이콘의 가벼운 표시 변경은 위 최종 웹/브라우저 검사를 실행했다.
- 개발 브라우저 120 frame×2, renderer 호출 p95/p99 desktop 0.5/1.0ms·Pixel 7 에뮬레이션 0.5/0.8ms. Frame interval p95/p99 desktop 16.7/16.8ms·모바일 에뮬레이션 33.4/33.4ms. 현재 개발 브라우저에서 모바일 60fps/16.7ms 목표는 달성하지 못했다. 실제 저사양 모바일 및 성능 이슈에서 별도 측정한다. 전송량의 500KiB 필수 게임 아트 제안은 235,022 bytes로 충족. 전체 PWA 초기 precache는 약 2.83 MiB(아트 23개 포함, 코드/HTML/WASM 포함).
- 미니 PC/물리 휴대폰 실제 성능, 실제 사용자의 플레이 관찰(#26/#27/#223)은 별도. 서버 규칙/공개 DTO/인증/광고 계약 변경 없이 배포 자산·표시만 구현했다.
