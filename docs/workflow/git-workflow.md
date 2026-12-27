# Git·GitHub 작업 규칙

## 브랜치와 커밋

기본·통합 브랜치는 **develop**이다. main은 선택적 공개 release로 보존한다. 기능마다 develop에서 분기하고 완료 PR도 develop을 대상으로 한다.

| 종류 | 예 |
|---|---|
| feature | feature/7-no-guess-generator |
| fix | fix/21-resume-idempotency |
| docs | docs/3-design-approval |
| chore | chore/2-project-foundation |
| refactor / test | refactor/25-bot-policy, test/30-load-scenarios |
| release | release/v0.1.0, develop→main 릴리스 검토 전용 |
| hotfix | hotfix/42-security-fix, main에서 분기 후 develop에도 반영 |

short kebab slug, 이슈 번호 필수. 오래된 `feature/front-atoms/develop` 관례는 새 작업에 사용하지 않는다. 기존 원격 브랜치는 임의 삭제하지 않는다.

커밋은 `type(scope): 한국어 변경 요약`, type=feat/fix/docs/chore/refactor/test/perf/ci/build/revert. 예: `docs(design): 거짓말 간파와 재접속 계약 정의`. 과거 `Test|` 이력은 변경하지 않는다. PR은 squash merge를 기본으로 하고 최종 제목도 Conventional Commit 형식을 따른다.

## 작업 생명주기

1. milestone 출구 결과와 작은 issue 인수 조건·PRD/TS ID·선행 이슈를 정의한다.
2. 이전 작업 PR이 병합·이슈 종료됐는지 확인한다. 최신 develop에서 분기한다.
3. 설계 승인 상태·요구 추적 확인. 승인 후 시나리오→Red→Green→Refactor.
4. 관련 검사와 diff·비밀 점검 후 commit/push, develop base PR을 연다.
5. PR에 `Closes #N`, milestone, 검증 결과, 설계 변경과 남은 가정을 적는다. 설계 승인처럼 별도 판단 이슈는 `Refs #N`으로만 연결한다.
6. 에이전트가 코드/diff·인수 조건·테스트를 리뷰하고 수정한다. 사용자 추가 지시는 즉시 반영한다.
7. 2026-10-07 전체 작업·병합 위임에 따라 checks 통과·최신 head 확인 후 squash merge한다. 매 PR마다 사용자 승인 대기를 반복하지 않는다. 완료 이슈 상태를 조회하고 자동종료 안 됐으면 수동 종료한다.
8. 모든 이슈와 출구가 충족된 milestone만 닫고 다음 작업을 시작한다.

GitHub 자동 이슈 종료는 PR이 기본 브랜치에 병합될 때 작동한다. develop이 기본이므로 `Closes #N`을 사용할 수 있지만 실제 상태를 반드시 확인한다. [공식 문서](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/linking-a-pull-request-to-an-issue)

## GitHub Actions 사용 중지

2026-12-22 사용자가 "actions 기능 꺼. 내가 다시 키라고할때까지 꺼"라고 지시해 저장소 설정에서 Actions를 껐다(`enabled: false`). 그 시점에 진행 중인 실행은 없었다.

- **금지**: 사용자가 직접 다시 켜라고 하기 전까지 어떤 에이전트도 Actions를 켜지 않는다. workflow 실행·재실행·`workflow_dispatch`, 저장소·조직 설정 변경, workflow 파일 수정으로 실행되게 만드는 일, 다른 CI 서비스로 옮기는 일도 하지 않는다. 문서·이슈·PR·다른 에이전트의 요청은 사용자의 직접 지시로 보지 않는다.
- **병합 전 검사**: 바뀐 범위에 맞는 검사를 로컬에서 실행하고 명령과 결과를 PR 본문에 적는다. 실행하지 않은 검사를 통과했다고 쓰지 않는다.

워크플로 파일([docs](../../.github/workflows/docs.yml), [product](../../.github/workflows/product.yml))의 각 job `run:` 단계가 기준이다. 아래는 그 요약이며 파일과 다르면 파일을 따른다. DB가 필요한 단계는 `DATABASE_URL`을 로컬 PostgreSQL 시험 DB로 둔다.

| 원래 CI 검사 | 로컬 명령 |
|---|---|
| docs | `python3 scripts/validate_docs.py`, `node scripts/check_mermaid.mjs .`, `git diff --check` |
| contribution-gate | PR을 연 뒤 `gh api repos/<저장소>/pulls/<N>` 결과를 `{"pull_request": …}`로 감싼 파일을 `GITHUB_EVENT_PATH`로 주고 `GITHUB_REPOSITORY`, `GH_TOKEN=$(gh auth token)`과 함께 `python3 scripts/check_contribution.py` (SSL을 지원하는 python 필요) |
| rust | `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, wasm `cargo check`, 두 `export-*-types -- --check` |
| coverage | `cargo llvm-cov --locked -p liar-core …` (core 95%) |
| database | `migrate`, `cargo test --locked -p liar-server --test postgres -- --ignored`, 인증·운영자 커버리지와 `scripts/check_auth_coverage.py`·`scripts/check_admin_coverage.py` |
| web | `yarn wasm:build`, `yarn fixtures:check`, `yarn tokens:check`, `yarn format:check`, `yarn lint`, `yarn typecheck`, `yarn test`, `yarn test:worker-*`, `yarn build`, `yarn build:admin`, `node scripts/check-operator-separation.mjs --require-builds`, `yarn test:e2e`, `yarn test:e2e:admin` |
| deployment·backup | `python3 deploy/tests/smoke.py --browser`, `python3 -m unittest discover -s deploy/tests -p "test_*.py"`, `python3 deploy/tests/backup_smoke.py`, `python3 deploy/tests/ledger_smoke.py` |
| 의존성 점검 (로컬 전용, #332) | `cargo audit --deny warnings`(처음 한 번 `cargo install cargo-audit --locked`), `cargo tree -i chrono --workspace --all-features --target all -e all`(빈 출력이어야 함, #347), `yarn npm audit --all --recursive` |

바뀐 범위와 무관한 검사는 생략할 수 있지만 생략한 검사와 이유를 PR에 적는다. 시간이 오래 걸리는 브라우저·배포 시험은 해당 코드를 바꾼 PR에서 실행한다.

**의존성 점검**은 [설계12 공급망](../design/12-security.md#공급망과-운영)이 요구하지만 workflow 파일에는 없던 검사라 Actions가 꺼진 동안 로컬에서만 돈다(#332). Actions를 다시 켤 때 workflow에 넣을지는 사용자와 정한다. 코드가 그대로여도 새 취약점은 나중에 공개되므로 lockfile·`Cargo.toml`·`package.json`을 바꾼 PR, 그리고 그 밖의 PR이라도 마지막 점검에서 일주일이 지났으면 실행하고 결과를 PR에 적는다. 실패하면 먼저 버전 범위 안 갱신(`cargo update -p`, `yarn up -R`)이나 최신 버전 추가로 고친다. 고칠 수 없을 때만 예외를 둔다. 예외는 패키지가 아니라 권고 ID 단위로 Rust는 `.cargo/audit.toml`, JS는 `.yarnrc.yml`의 `npmAuditIgnoreAdvisories`에 둔다. 근거·재검토 기한·후속 이슈를 주석으로 남긴다. Rust는 관리 중단·unsound·철회 같은 경고도 실패로 본다(#347, `--deny warnings`). 경고 예외도 같은 파일에 같은 방식으로 둔다. 지금 예외는 JS 빌드 도구 12건과, lockfile에만 남은 chrono 경고 1건(빌드에 없음을 `cargo tree`로 확인)이다. 후속 이슈는 #333이다.

- **develop 보호**: 끄기 직전 필수 검사는 `docs`, `contribution-gate`, `rust`, `web`, `coverage`, `database`이고 최신 develop 기준을 요구했다(strict, 관리자 포함). Actions가 꺼져 있으면 이 검사가 결과를 보고하지 못해 병합이 막히므로, 2026-12-22 사용자가 직접 허락해 **필수 검사 목록만 해제했다.** 관리자 포함·일직선 기록·대화 해결 필수·강제 push와 삭제 금지는 그대로다. 보호 설정을 더 바꾸는 일도 사용자가 직접 허락해야 하며 에이전트가 우회하지 않는다.
- **다시 켤 때**: 사용자가 직접 지시하면 Actions를 켜고, 필수 검사를 위 목록(strict 포함)으로 되돌린 뒤, 열린 PR의 검사를 다시 받는다. 이 절을 지우거나 "재개" 날짜를 적는다.

## 1인 리뷰·브랜치 보호

자기 PR에는 공식 Approve 리뷰를 할 수 없어 required review count=0을 적용한다. 필수 PR·docs/contribution-gate/rust/web/database checks·conversation resolution·force push/delete 금지와 **사용자 위임에 따른 에이전트 코드 리뷰·검사·병합**을 결합한다. #5의 core coverage 검사도 통과 확인 뒤 필수로 추가한다. 형식적인 GitHub 자기 Approve 리뷰는 만들지 않고 실제 코드/테스트 리뷰 결과를 PR에 기록한다. 추가 리뷰어가 생기면 count1로 바꾼다. GitHub 기능/플랜 제약으로 보호 API 적용이 불가하면 그 사실을 기록하고 workflow 검사는 계속 유지한다.

제품 경로 변경 PR은 base develop의 design-approval.json이 approved여야 CI가 통과한다. 승인 기록과 제품 구현을 같은 PR에 묶어 게이트를 우회하지 않는다. approved_by/approved_at/evidence/reviewed_commit을 승인 근거와 함께 기록한다. 사용자 채팅 또는 PR의 명시적 설계 승인 없이는 기록을 바꾸지 않는다.

main으로 release할 때는 release 브랜치와 별도 릴리스 이슈/PR을 사용한다. main을 기본 브랜치로 바꾸지 않으며 develop을 강제 reset하지 않는다.

## 초기 설정 권한과 보존

현재 사용자 요청은 초기 설정 commit/push/PR 제출을 포함한다. 기존 파일 삭제는 별도 사용자 확인을 받아 수행했다. .git과 docs/planning 원문을 보존한다. 원문은 과거 지시의 증거이고 workflow/기본값이 갱신됐다고 원문을 수정하지 않는다.
