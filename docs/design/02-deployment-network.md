# 02. 배포와 네트워크

> 대응: FR10/16, NFR02/07 · Compose/nginx·백업/복구·운영 도구는 구현됨. 실제 호스트/Tunnel·매체·용량 검수는 #24/#25/#26에 남는다. [현행 변경표](19-design-evolution.md)

```mermaid
flowchart TD
  User[사용자 HTTPS 443] --> CF[Cloudflare DNS CDN WAF]
  CF --> Tunnel[인증된 outbound Tunnel]
  subgraph Home[홈 미니 PC Docker Compose]
    Tunnel --> Connector[cloudflared]
    Connector --> Nginx[nginx 8080 내부]
    Nginx --> Server[server 3000 내부]
    Server --> DB[(postgres 5432 내부)]
    Server --> Egress[외부요청 전용 network]
    Egress --> Providers[OAuth와 JWKS HTTPS]
    DB --> Dump[pg_dump 전용 백업 작업]
    Dump --> Backup[암호화 백업 별도 매체]
  end
```

Tunnel은 origin에 공개 IP를 부여하지 않고 outbound 연결을 만든다. 집 IP와 origin DNS를 공개하지 않고 라우터 포트포워딩을 설정하지 않는다. [Cloudflare 공식 문서](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/)

## 운영체제별 실행 파일 (#349)

Mac·Linux·Windows의 시작 파일은 각 환경의 같은 명령을 호출한다. 테스트망은 저장소의 시험 전용 서버, 모의 로그인, 게임용 시험 DB와 운영자용 별도 시험 DB를 사용한다. 기본 주소는 loopback이다. 다른 기기에서 게임을 시험할 때는 사설 IPv4, 인증서의 DNS 이름과 별도 HTTPS 인증서를 지정한다. 웹만 해당 주소에 바인딩하고 제어용 시험 경로는 내보내지 않는다. 운영자 콘솔은 계속 loopback에서 시험한다.

배포망은 기존 운영 Compose와 외부 설정 파일을 사용한다. 실행 파일은 기본 게임, 공개 Tunnel, 사설 운영자 콘솔을 명시적으로 선택한다. 공개 연결과 운영자 연결은 각각 별도 동작이다. 게임을 종료할 때는 먼저 서버의 저장과 종료를 기다리고, 운영자가 기록을 확인한 뒤 나머지 서비스를 정지한다. 테스트와 배포 모두 로그는 해당 터미널 또는 Compose에서 읽는다.

## 목표 망 분리 (2026-12-21)

[ADR0111](../adr/0111-operator-network-and-service.md)에 따라 Edge(DMZ 역할)·게임 서비스망·데이터망·운영자 전용망을 구분한다. Edge에는 Tunnel connector와 게임 Nginx, 게임 서비스망에는 권위 Rust 서버, 데이터망에는 PostgreSQL/전용 유지보수 작업, 운영망에는 별도 운영자 웹/API를 배치한다. 운영자 접근은 VPN 등 사설 HTTPS 경로와 별도 운영자 인증을 거친다. 게임 서버에는 공개 inbound 포트를 열지 않으며 DB는 지정된 게임/관리 서비스 역할만 접근한다. 목표 통신 허용표·독립 배포·권한과 검증은 [설계22](22-operator-service.md)를 따른다. #260에서 사설 접근은 Tailscale `serve`(Funnel 금지·ACL 운영자 기기 제한·outbound 전용으로 포트포워딩 없음)로 정했다. 서비스별 망 배치와 ops 망은 [설계23 배포 구성](23-operator-console.md#배포-구성)을 따른다.

아래 네트워크 표는 현재 `deploy/compose.yml`의 구현 상태다. 운영자 구역은 별도 `deploy/admin/admin.compose.yml`로 구성하며 [설치 절차](../workflow/operator-console.md)와 [#266 검증](../verification/266-operator-deployment.md)에서 확인한다. 실제 VLAN/물리 DMZ는 미구성이고 단일 호스트 검수는 #24에서 수행한다.

## 네트워크와 포트

| 네트워크 | 연결 컨테이너 | host 포트 |
|---|---|---|
| edge | cloudflared, nginx | 없음 |
| app: internal | nginx, server | 없음 |
| db: internal | server, postgres, migration/grant, 백업 작업 | 없음 |
| admin_db: internal | postgres, 운영자 API·운영자 DB 설정 작업 | 없음 |
| outbound | server의 OAuth/JWKS/Apple 외부 요청 | 없음 |
| 운영자 스택: mgmt(internal)·ts_outbound | tailscale, admin-web, admin-server | 없음. Tailscale 사설 HTTPS로만 접근. admin-server는 밖으로 나가는 망이 없다(ADR0114) |
| 호스트 운영 접근 | 로컬 SSH 또는 사용자 VPN | 게임 배포에서 추가 공개하지 않음 |

nginx는 정적 자산을 제공하고 `/api/`(WS는 `/api/v1/ws`)와 최소 `/health/live`, `/health/ready`만 고정 server로 프록시한다. 실제 client IP는 trusted proxy 경로에서만 해석하며 사용자가 보낸 헤더를 신뢰하지 않는다. CDN은 hash 자산만 장기 캐시, WS/API/닉네임·순위 응답은 cache bypass, HTML은 짧은 재검증을 사용한다. cloudflared egress는 공식 Tunnel 연결 요구사항을 운영 환경에서 확인한다. WAF 기능과 무료 한도는 사용 중 플랜에서 검증하며 유료 플랜을 전제로 하지 않는다.

## 저장소와 비밀

PostgreSQL 데이터는 전용 볼륨, 앱은 non-root/read-only rootfs, 임시 파일은 제한된 tmpfs를 사용한다. DB 비밀번호·Tunnel 토큰은 host의 권한 제한 파일/Compose secret으로 전달하고 저장소에 넣지 않는다. 개발용 DB를 인터넷에 바인딩하지 않는다.

## 장애와 백업

인터넷·전원 장애 시 새 온라인 매치를 시작하지 않는다. 이미 캐시된 클라이언트는 별도 로컬 봇/데일리 연습을 제공한다. 비정상 서버 재시작 시 진행 매치는 abort로 복구하고 정상 완료에 포함하지 않는다. 정상 종료는 새 매칭을 막고 기존 판/저장을 최대300초 drain한다. 백업 복원 대상은 quarantine을 유지하며 최신 권리 원장·원본 writer 차단·보존 정리 후에만 명시 재개한다. 자체 광고 완료 카운터는 ADR0091에서 제거했다. 매일 pg_dump와 별도 매체 복사, 월1회 복구 검증을 수행한다. [DB](07-database.md), [운영 절차](16-observability-ops.md)를 따른다.

RPO≤24시간·RTO≤2시간은 운영 목표다. 전원·회선·장비가 없으면 달성 보장하지 않는다. 초기 미니 PC OS·CPU/RAM·업로드 속도·회선 약관은 운영자 확인 사항이다.

#97 FR14/16·NFR01/02/05/07/08·TS15/16/20/21/31/35/36 → [ADR0044](../adr/0044-online-storage-owner.md) → 같은 raw 연결의 session lock/write·bounded 큐/2초 deadline·owner loss ready/프로세스 종료·실제 PG/HTTP 검증 → [검증97](../verification/97-online-storage-owner.md). 기존 인스턴스를 종료한 뒤 단일 새 인스턴스로 교체하며 journal/startup abort/OS kill-restart 결과 복구는 다음 작업이다.


#122: [ADR0057](../adr/0057-authenticated-daily-timing-http.md). LIAR_DAILY_TICKETS 기본64/엄격1..20000, 같은 authority/단조 clock registry를 main/fixture HTTP와 실제 invalidator에 주입. 중복 authority invalidation 금지·매 요청 reap-before-bind.

#124: [ADR0058](../adr/0058-public-daily-rankings.md)의 public rankings는 요청2/global20초당·전체HTTP2초·입력4KiB/응답64KiB를 적용한다. 인증 데일리와 공개 조회는 동일 BoundedReplayVerifier clone의 CPU2/2초를 공유한다. IP/브라우저별 추적 키를 만들지 않는다. forward migration202610120002를 serving/HTTPS 검증 전에 별도로 적용한다.


#211 FR01/10/11/14/16·NFR01/02/05/07/08·TS15/16/18/19/20/21/26/28/31/35/36 → [ADR0097](../adr/0097-isolated-container-deployment.md) → locked source 이미지·파일secret/nonroot·공개포트0·nginx32locale/오류·API/WS·정상stop → [검증211](../verification/211-isolated-container-deployment.md). 실제계정/호스트24·백업25/성능26/83은별도다.
