import { expect, test, type Page } from "@playwright/test";
import { mkdir } from "node:fs/promises";
import {
  person,
  reauthenticate,
  register,
  signIn,
  skip,
  type Person,
} from "./person";

const SHOTS = "test-results/admin-screens";
const shot = async (page: Page, name: string) => {
  await expect(page.getByText("불러오는 중")).toHaveCount(0);
  await page.screenshot({ path: `${SHOTS}/${name}.png`, fullPage: true });
};
const open = (page: Page, name: string) =>
  page.getByRole("navigation").getByRole("link", { name }).click();
const row = (page: Page, name: string) =>
  page.getByRole("row").filter({ has: page.getByRole("rowheader", { name }) });

test.describe.configure({ mode: "serial" });
let owner: Person;
let moderator: Person;

test.beforeAll(async ({ browser }) => {
  await mkdir(SHOTS, { recursive: true });
  // The console's Permissions-Policy must leave copying to the page (ADR0115).
  owner = await person(browser, {
    permissions: ["clipboard-read", "clipboard-write"],
  });
  moderator = await person(browser);
});
test.afterAll(async () => {
  // Nothing on any page may leave the private site or break its content policy.
  expect([...owner.strayed, ...moderator.strayed]).toEqual([]);
  await owner.close();
  await moderator.close();
});

test("a passkey that nobody registered learns nothing", async ({ browser }) => {
  const stranger = await person(browser);
  const { page } = stranger;
  await page.goto("/audit");
  await expect(
    page.getByRole("heading", { name: "운영자 로그인" }),
  ).toBeFocused();
  await expect(page.getByText("STAGING")).toBeVisible();
  await shot(page, "01-login");

  // Nothing about anyone is asked for: the device chooses its passkey, and this one is unknown.
  await stranger.authenticator.plant();
  await page.getByRole("button", { name: "패스키로 로그인" }).click();
  await expect(page.getByRole("alert")).toHaveText(
    "이 패스키로는 로그인할 수 없습니다. 초대를 받았다면 초대 코드로 등록하세요.",
  );
  expect(
    (await stranger.context.cookies()).map((cookie) => cookie.name),
  ).not.toContain("__Host-liar_admin");

  await page.getByRole("button", { name: "초대 코드로 등록" }).click();
  await page.getByLabel("초대 코드").fill("AAAAA-AAAAA-AAAAA-AAAAA");
  await page.getByRole("button", { name: "다음" }).click();
  await expect(page.getByRole("alert")).toHaveText(/사용할 수 없는 초대 코드/);
  await stranger.close();
});

test("the first owner registers with the host's code and signs in again", async () => {
  const { page, context } = owner;
  const code = await (await page.request.post("/__fixture/bootstrap")).text();
  await register(owner, code.toLowerCase(), "첫 관리자", "업무용 노트북");
  await expect(page).toHaveURL(/\/dashboard$/);
  const [session, ...others] = await context.cookies();
  expect(others).toEqual([]);
  expect(session).toMatchObject({
    name: "__Host-liar_admin",
    httpOnly: true,
    secure: true,
    sameSite: "Strict",
    path: "/",
  });
  expect(
    await page.evaluate(() =>
      JSON.stringify({ ...localStorage, ...sessionStorage }),
    ),
  ).toBe("{}");
  expect((await page.request.post("/__fixture/bootstrap")).status()).toBe(409);
  await open(page, "내 계정");
  await expect(row(page, "업무용 노트북")).toContainText(
    "마지막 패스키는 삭제할 수 없습니다",
  );
  await shot(page, "02-me");

  await page.getByRole("button", { name: "로그아웃" }).click();
  await expect(
    page.getByRole("heading", { name: "운영자 로그인" }),
  ).toBeVisible();
  await expect(page.getByText("세션이 끝났습니다")).toBeHidden();

  await owner.authenticator.verify(false);
  await signIn(owner);
  await expect(page.getByRole("alert")).toHaveText(
    /패스키 확인이 취소되었거나/,
  );
  await owner.authenticator.verify(true);
  await page.getByRole("button", { name: "패스키로 로그인" }).click();
  await expect(page.getByRole("heading", { name: "대시보드" })).toBeVisible();
});

test("the owner invites a moderator, who sees only their own part", async () => {
  const { page } = owner;
  await open(page, "운영자");
  await page.getByRole("button", { name: "운영자 초대" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("역할").selectOption("moderator");
  const create = dialog.getByRole("button", { name: "초대 코드 만들기" });
  await expect(create).toBeDisabled();
  await shot(page, "03-invite-reauth");
  await reauthenticate(page);
  await create.click();
  const code = await dialog.locator(".invitation-code").innerText();
  expect(code).toMatch(/^([A-Z2-9]{5}-){3}[A-Z2-9]{5}$/);
  await shot(page, "04-invitation-code");
  await dialog.getByRole("button", { name: "복사", exact: true }).click();
  await expect(dialog.getByText("복사했습니다")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(code);
  await dialog.getByRole("button", { name: "닫기" }).click();
  await expect(page.getByText(code)).toBeHidden();

  await register(moderator, code, "둘째 운영자", "집 데스크톱");
  const { page: theirs } = moderator;
  await expect(theirs.getByRole("navigation").getByRole("link")).toHaveText([
    "대시보드",
    "실시간 방·매치",
    "공지",
    "점검",
    "기능 스위치",
    "이용자 검색",
    // The badge counts the fixture's open reports; the spoken part says what the number is.
    "신고 큐3 미처리 신고 3건, 40시간 넘은 신고 1건",
    "데일리",
    "작업 현황",
    "감사 로그",
    "내 계정",
  ]);
  await theirs.goto("/operators");
  await expect(theirs.getByRole("heading", { level: 1 })).toHaveText(
    "이 화면을 볼 권한이 없습니다.",
  );
  await open(theirs, "감사 로그");
  await expect(theirs.getByText("내 기록만 표시됩니다")).toBeVisible();
  await expect(
    theirs.getByRole("cell", { name: "둘째 운영자" }).first(),
  ).toBeVisible();
  await expect(theirs.getByText("첫 관리자")).toBeHidden();
});

test("changing a role ends that operator's session at once", async () => {
  const { page } = owner;
  await page.reload();
  await skip(page, 301);
  await row(page, "둘째 운영자")
    .getByRole("button", { name: "역할 변경" })
    .click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("새 역할").selectOption("viewer");
  // Only the server's clock moved, so the page still believes the last check is valid.
  await dialog.getByRole("button", { name: "역할 변경" }).click();
  await expect(dialog.getByRole("alert")).toHaveText(
    "패스키 확인이 만료되었습니다. 다시 확인하세요.",
  );
  await reauthenticate(page);
  await expect(dialog.getByRole("alert")).toBeHidden();
  await dialog.getByRole("button", { name: "역할 변경" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "viewer" }),
  ).toHaveText("둘째 운영자 계정의 역할을 viewer(으)로 바꿨습니다.");
  await expect(row(page, "둘째 운영자")).toContainText("viewer");
  await expect(row(page, "첫 관리자").getByRole("button")).toHaveCount(0);
  await shot(page, "05-operators");

  const { page: theirs } = moderator;
  await open(theirs, "내 계정");
  await expect(
    theirs.getByText("세션이 끝났습니다. 다시 로그인하세요."),
  ).toBeVisible();
  await signIn(moderator);
  // A viewer reads the game but keeps no audit log of their own.
  await expect(theirs.getByRole("navigation").getByRole("link")).toHaveText([
    "대시보드",
    "실시간 방·매치",
    "공지",
    "점검",
    "기능 스위치",
    "이용자 검색",
    /^신고 큐3 /,
    "데일리",
    "작업 현황",
    "내 계정",
  ]);
  // A viewer reads reports and the live game, but has no button that acts on them.
  await open(theirs, "실시간 방·매치");
  await expect(theirs.locator("mark", { hasText: "4b7d93" })).toBeVisible();
  await expect(
    theirs.getByRole("button", { name: /무효 종료|닫기|이름 초기화/ }),
  ).toHaveCount(0);
  await open(theirs, "신고 큐");
  await expect(theirs.locator("tbody tr")).toHaveCount(3);
  await expect(
    theirs.getByRole("button", { name: /신고 조치|신고 기각/ }),
  ).toHaveCount(0);
});

test("a second passkey can be added and removed, and another session ended", async ({
  browser,
}) => {
  const { page } = owner;
  await open(page, "내 계정");
  await page.getByRole("button", { name: "패스키 추가" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("이 기기의 이름").fill("예비 보안 키");
  await dialog.getByRole("button", { name: "패스키 추가" }).click();
  // The same device is refused, because one lost device must not take both passkeys with it.
  await expect(dialog.getByRole("alert")).toHaveText(
    "이 기기의 패스키는 이미 등록되어 있습니다.",
  );
  await owner.authenticator.replace();
  await dialog.getByRole("button", { name: "패스키 추가" }).click();
  await expect(row(page, "예비 보안 키")).toBeVisible();

  // Another browser without the passkey gets no session.
  const second = await person(browser);
  await second.page.goto("/");
  await second.page.getByRole("button", { name: "패스키로 로그인" }).click();
  await expect(second.page.getByRole("alert")).toHaveText(
    /패스키 확인이 취소되었거나/,
    {
      timeout: 15_000,
    },
  );
  expect((await second.context.cookies()).map((cookie) => cookie.name)).toEqual(
    ["__Host-liar_admin_flow"],
  );
  await second.close();

  await row(page, "업무용 노트북").getByRole("button").click();
  await shot(page, "06-remove-passkey");
  await dialog.getByRole("button", { name: "삭제" }).click();
  await expect(row(page, "업무용 노트북")).toHaveCount(0);

  // The same person signs in from another tab's cookie jar, then this one ends it.
  await page.getByRole("button", { name: "로그아웃" }).click();
  await signIn(owner);
  await expect(page.getByRole("heading", { name: "대시보드" })).toBeVisible();
  const kept = await owner.context.cookies();
  await owner.context.clearCookies();
  await signIn(owner);
  await open(page, "내 계정");
  await expect(
    page.getByRole("rowheader", { name: /다른 기기/ }),
  ).toBeVisible();
  await row(page, "다른 기기").getByRole("button", { name: "종료" }).click();
  await expect(page.getByText("세션을 종료했습니다.")).toBeVisible();
  const ended = await browser.newContext({ ignoreHTTPSErrors: true });
  await ended.addCookies(kept);
  const reply = await ended.request.get("/api/session", {
    headers: { "x-liar-admin": "1" },
  });
  expect(reply.status()).toBe(401);
  await ended.close();
});

test("the audit log filters, and shows refusals without identities", async () => {
  const { page } = owner;
  await open(page, "감사 로그");
  await expect(
    page.getByRole("cell", { name: /로그인 거절/ }).first(),
  ).toBeVisible();
  // No command has reached the game server yet, which is not a full match.
  const matched = page
    .getByRole("region", { name: "감사 대조 · 최근 7일" })
    .getByRole("group", { name: "일치" });
  await expect(matched).toHaveText("일치대조할 명령 없음");
  await shot(page, "07-audit");
  await page.getByLabel("결과").selectOption("denied");
  await expect(page.locator("tbody .outcome--succeeded")).toHaveCount(0);
  await expect(page.locator("tbody")).toContainText("패스키 불일치");
  await page.getByLabel("동작").selectOption("operator.role_changed");
  await expect(page.getByText("조건에 맞는 기록이 없습니다.")).toBeVisible();
  await page.getByRole("button", { name: "필터 지우기" }).click();
  await page.getByLabel("동작").selectOption("operator.role_changed");
  await expect(page.locator("tbody tr")).toHaveCount(1);
  await expect(page.locator("tbody")).toContainText("moderator → viewer");
  await page
    .getByLabel("운영자", { exact: true })
    .selectOption({ label: "둘째 운영자" });
  await expect(page.getByText("조건에 맞는 기록이 없습니다.")).toBeVisible();
  const text = await page.locator("body").innerText();
  // Invitation codes are shown once, never in the log.
  expect(text).not.toMatch(/([A-Z2-9]{5}-){3}[A-Z2-9]{5}/);
});

test("English, small screens and the keyboard work", async () => {
  const { page } = owner;
  await page.getByRole("button", { name: "English" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Audit log");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Audit log");
  await page.getByRole("button", { name: "한국어" }).click();

  for (const width of [360, 390, 1024]) {
    await page.setViewportSize({ width, height: 800 });
    for (const path of [
      "/me",
      "/operators",
      "/audit",
      "/dashboard",
      "/live",
      "/reports",
      "/dailies",
      "/jobs",
    ]) {
      await page.goto(path);
      await expect(page.locator("table").first()).toBeVisible();
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      );
      expect(overflow, `${path} at ${width}px`).toBeLessThanOrEqual(0);
      if (width === 360) await shot(page, `08-mobile${path.replace("/", "-")}`);
    }
  }
  await page.setViewportSize({ width: 390, height: 800 });
  const menu = page.getByRole("button", { name: "메뉴" });
  await expect(page.getByRole("navigation")).toBeHidden();
  await menu.click();
  await expect(menu).toHaveAttribute("aria-expanded", "true");
  await open(page, "운영자");
  await expect(page.getByRole("heading", { level: 1 })).toBeFocused();
  await page.setViewportSize({ width: 1440, height: 1000 });

  const invite = page.getByRole("button", { name: "운영자 초대" });
  await invite.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect(invite).toBeFocused();
});

test("the owner reads the game without any secret reaching a page", async () => {
  const { page } = owner;
  const secrets = /5ec2e75e|replay-marker|d16e57d1/;
  const clean = async () =>
    expect(await page.locator("body").innerText()).not.toMatch(secrets);

  await open(page, "대시보드");
  await expect(
    page.getByText(/^관측 \d\d:\d\d:\d\d · \d+초 전$/),
  ).toBeVisible();
  await expect(page.getByRole("group", { name: "활성 매치" })).toContainText(
    "1:1 1 · 봇 0 · 다인 1",
  );
  await expect(
    page.getByRole("group", { name: "24시간 완료 매치" }),
  ).toContainText("2중단 0");
  await expect(page.getByRole("group", { name: "복구 격리" })).toContainText(
    "해제 · 조회 가능",
  );
  // Nothing is scheduled or switched off yet; the fixture's three reports are open.
  const operations = page.getByRole("region", { name: "운영 상태" });
  await expect(operations.getByRole("group", { name: "점검" })).toHaveText(
    "점검예정 없음",
  );
  await expect(
    operations.getByRole("group", { name: "기능 스위치" }),
  ).toHaveText("기능 스위치모두 켜짐");
  await expect(
    operations.getByRole("group", { name: "미처리 신고" }),
  ).toHaveText("미처리 신고340시간 넘은 미처리 1");
  await expect(page.getByRole("row", { name: /2026-12-14/ })).toContainText(
    "412",
  );
  await expect(page.getByText("31.4%")).toBeVisible();
  await expect(page.getByRole("row", { name: /지표 집계/ })).toContainText(
    "pg_timeout",
  );
  await clean();
  await shot(page, "10-dashboard");

  // The game server stops answering: no number stays on screen as if it were current.
  await page.request.post("/__fixture/live/down");
  await expect(
    page.getByText(/^게임 서버 응답 없음 · 마지막 관측 \d\d:\d\d:\d\d$/),
  ).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole("group", { name: "활성 매치" })).toHaveText(
    "활성 매치—자료 없음",
  );
  await shot(page, "11-dashboard-unavailable");
  await page.request.post("/__fixture/live/up");

  await open(page, "실시간 방·매치");
  await expect(page.locator("mark", { hasText: "4b7d93" })).toBeVisible();
  // Each seat shows what its opponents already see, nothing of its board.
  await expect(
    page.getByRole("list", { name: /4b7d93/ }).getByRole("listitem"),
  ).toHaveText([
    "밤하늘지뢰 · 열린 안전 칸 186 / 381",
    "봇 · 열린 안전 칸 143 / 381 · 재연결 중",
  ]);
  // A room name is shown as the text a player typed, never as markup.
  await expect(
    page.getByRole("cell", { name: "<b>주말 지뢰 모임</b>", exact: true }),
  ).toBeVisible();
  // The owner may act on a room or a match; what each does is tested with the report queue.
  await expect(
    page.getByRole("button", { name: "4b7d93 무효 종료" }),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "<b>주말 지뢰 모임</b> 라운드 후 닫기" }),
  ).toBeVisible();
  await clean();
  await shot(page, "12-live");
  await page
    .getByRole("list", { name: /4b7d93/ })
    .getByRole("link", { name: "밤하늘지뢰" })
    .click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "밤하늘지뢰",
  );
  await expect(page.locator("tbody tr")).toHaveCount(2);
  await expect(
    page.getByRole("group", { name: "공식 데일리 완료 (90일)" }),
  ).toContainText("1");
  await clean();
  await shot(page, "13-player");

  await page.getByRole("link", { name: /3c4d5e/ }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "매치 3c4d5e",
  );
  await expect(page.locator("tbody")).toContainText("2봇패902");
  await expect(page.getByText("05:12")).toBeVisible();
  await clean();
  await shot(page, "14-match");

  await open(page, "이용자 검색");
  await page.getByLabel("검색어").fill("a");
  await page.getByRole("button", { name: "검색" }).click();
  await expect(page.getByRole("alert")).toHaveText(/닉네임 앞 2~16자/);
  await page.getByLabel("검색어").fill("밤하");
  await page.getByRole("button", { name: "검색" }).click();
  await expect(page.getByRole("link", { name: "밤하늘지뢰" })).toBeVisible();
  await expect(page.getByRole("link", { name: "쿼카" })).toHaveCount(0);
  expect(page.url()).not.toContain("밤하");
  await shot(page, "15-search");

  await open(page, "데일리");
  await page.getByRole("button", { name: /기록 보기/ }).click();
  await expect(page.getByRole("row", { name: /1:23\.456/ })).toContainText(
    "밤하늘지뢰",
  );
  await clean();
  await shot(page, "16-daily");

  await open(page, "작업 현황");
  await expect(page.getByRole("region", { name: "권리 원장" })).toContainText(
    "최근 90일 동안 기록이 없습니다",
  );
  await expect(page.getByRole("region", { name: "지표 집계" })).toContainText(
    "pg_timeout",
  );
  await shot(page, "17-jobs");

  // Each opened player and match left one audit record, the searches none.
  await open(page, "감사 로그");
  await expect(page.locator("tbody")).toContainText("account.viewed");
  await expect(page.locator("tbody")).toContainText("match.viewed");
  await expect(
    page.locator("tbody .table__id", { hasText: "account.viewed" }),
  ).toHaveCount(1);
});

test("a disabled operator is refused like a stranger and comes back only through a rejoin invitation", async () => {
  const { page } = owner;
  await open(page, "운영자");
  const id = await row(page, "둘째 운영자").locator(".table__id").innerText();
  await row(page, "둘째 운영자")
    .getByRole("button", { name: "비활성화" })
    .click();
  await reauthenticate(page);
  await shot(page, "09-disable");
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "비활성화" })
    .click();
  await expect(row(page, "둘째 운영자")).toContainText("비활성 ·");
  await expect(row(page, "둘째 운영자").getByRole("button")).toHaveText(
    "복귀 초대",
  );

  const { page: theirs } = moderator;
  await theirs.reload();
  await expect(
    theirs.getByRole("heading", { name: "운영자 로그인" }),
  ).toBeVisible();
  await theirs.getByRole("button", { name: "패스키로 로그인" }).click();
  await expect(theirs.getByRole("alert")).toHaveText(
    "이 패스키로는 로그인할 수 없습니다. 초대를 받았다면 초대 코드로 등록하세요.",
  );

  // The owner brings them back to the same record; the old device stops counting.
  await row(page, "둘째 운영자").getByRole("button").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("돌아올 역할")).toHaveValue("viewer");
  await dialog.getByLabel("돌아올 역할").selectOption("moderator");
  await dialog.getByRole("button", { name: "복귀 코드 만들기" }).click();
  const code = await dialog.locator(".invitation-code").innerText();
  await dialog.getByRole("button", { name: "닫기" }).click();
  await moderator.authenticator.replace();
  await register(moderator, code, "돌아온 운영자", "새 노트북");
  await page.reload();
  await expect(row(page, "돌아온 운영자")).toContainText("활성");
  await expect(row(page, "돌아온 운영자").locator(".table__id")).toHaveText(id);
  await expect(row(page, "돌아온 운영자")).toContainText("moderator");
  await expect(row(page, "둘째 운영자")).toHaveCount(0);
});

test("measures reach the game server, and one without an end needs the owner's fresh passkey", async () => {
  const { page } = owner;
  // Long after the last passkey check: a measure with an end does not ask for one.
  await skip(page, 301);
  await open(page, "이용자 검색");
  await page.getByLabel("검색어").fill("밤하");
  await page.getByRole("button", { name: "검색" }).click();
  await page.getByRole("link", { name: "밤하늘지뢰" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    "밤하늘지뢰",
  );
  await expect(page.getByText("활성 제재 없음")).toBeVisible();
  await expect(page.getByText("제재 이력이 없습니다.")).toBeVisible();

  await page.getByRole("button", { name: "이용 정지", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("패스키 재인증 필요")).toHaveCount(0);
  const week = dialog.getByRole("button", { name: "7일 이용 정지 적용" });
  await expect(week).toBeDisabled();
  await dialog.getByLabel("사유 코드").selectOption("abusive_play");
  await dialog.getByLabel("운영 메모").fill("신고 R-2291 확인");
  await expect(dialog.getByText("12/200자")).toBeVisible();
  await shot(page, "18-sanction-dialog");
  await week.click();
  await expect(dialog).toBeHidden();
  await expect(
    page.getByRole("status").filter({ hasText: "적용했습니다" }),
  ).toBeVisible();
  await expect(page.getByText("이용 정지 중")).toBeVisible();
  const timed = page.getByRole("row").filter({ hasText: "부적절한 플레이" });
  await expect(timed).toContainText("활성");
  await expect(timed).toContainText("첫 관리자");

  await page.getByRole("button", { name: /영구 정지/ }).click();
  await expect(
    dialog.getByRole("heading", { name: "밤하늘지뢰 계정에 영구 이용 정지" }),
  ).toBeVisible();
  await dialog.getByLabel("사유 코드").selectOption("cheating_suspected");
  const retype = dialog.getByLabel("확인을 위해 밤하늘지뢰를 입력하세요");
  const endless = dialog.getByRole("button", { name: "영구 이용 정지 적용" });
  await retype.fill("밤하늘");
  await expect(endless).toBeDisabled();
  await retype.fill("밤하늘지뢰");
  // Only the server's clock moved, so the page may still believe the last check counts.
  if (await endless.isEnabled()) {
    await endless.click();
    await expect(dialog.getByRole("alert")).toHaveText(
      "패스키 확인이 만료되었습니다. 다시 확인하세요.",
    );
  }
  await reauthenticate(page);
  await shot(page, "19-permanent-dialog");
  await endless.click();
  await expect(dialog).toBeHidden();
  const permanent = page.getByRole("row").filter({ hasText: "부정행위 의심" });
  await expect(permanent).toContainText("종료 없음");

  await timed.getByRole("button", { name: "이용 정지 해제" }).click();
  await expect(dialog.getByText(/패스키/)).toHaveCount(0);
  await dialog.getByLabel("해제 사유").selectOption("early_release");
  await dialog.getByRole("button", { name: "해제", exact: true }).click();
  await expect(timed).toContainText("해제됨 · 조기 해제");
  await permanent.getByRole("button", { name: "이용 정지 해제" }).click();
  await expect(dialog.getByText("패스키 확인됨")).toBeVisible();
  await dialog.getByLabel("해제 사유").selectOption("issued_in_error");
  await dialog.getByRole("button", { name: "해제", exact: true }).click();
  await expect(permanent).toContainText("해제됨 · 잘못 발행");
  await expect(page.getByText("활성 제재 없음")).toBeVisible();
  await expect(page.getByRole("button", { name: /해제$/ })).toHaveCount(0);
  await shot(page, "20-player-measures");

  await open(page, "데일리");
  await page.getByRole("button", { name: /기록 보기/ }).click();
  const record = page.getByRole("row", { name: /1:23\.456/ });
  await record.getByRole("button", { name: "밤하늘지뢰 기록 무효화" }).click();
  await dialog.getByLabel("사유 코드").selectOption("cheating_suspected");
  await dialog.getByRole("button", { name: "무효화", exact: true }).click();
  await expect(record).toContainText("무효화됨");
  await expect(record.getByRole("rowheader")).toHaveText("—");
  await shot(page, "21-daily-invalidated");
  await record.getByRole("button", { name: "밤하늘지뢰 기록 복원" }).click();
  await dialog.getByLabel("복원 사유").selectOption("issued_in_error");
  await dialog.getByRole("button", { name: "복원", exact: true }).click();
  await expect(record).toContainText("순위 반영");
  await expect(record.getByRole("rowheader")).toHaveText("1");

  // Each command left its request and the game server's answer; the note stays here.
  await open(page, "감사 로그");
  const log = page.locator("tbody");
  for (const action of [
    "sanction.suspend",
    "sanction.lift",
    "daily.invalidate",
    "daily.restore",
  ])
    await expect(log).toContainText(action);
  await expect(log).toContainText("메모 “신고 R-2291 확인”");
  await expect(log).toContainText("7일");
  await expect(log).toContainText("영구");
});

/** A `datetime-local` value this many seconds from now, in the browser's own time zone. */
const later = (page: Page, seconds: number) =>
  page.evaluate((ahead) => {
    const date = new Date(Date.now() + ahead * 1000);
    const pad = (value: number) => String(value).padStart(2, "0");
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
  }, seconds);
/** The passkey step appears only when the last check is older than five minutes. */
async function checkIfAsked(page: Page) {
  const dialog = page.getByRole("dialog");
  if (await dialog.getByRole("button", { name: "패스키로 재인증" }).count())
    await reauthenticate(page);
}

test("notices, maintenance and switches reach the game and are written in the audit log", async () => {
  const { page } = owner;
  const dialog = page.getByRole("dialog");
  await open(page, "공지");
  await expect(page.getByText("30일 안의 공지가 없습니다.")).toBeVisible();
  await page.getByRole("button", { name: "새 공지" }).click();
  const publish = dialog.getByRole("button", { name: "공지 게시" });
  await expect(publish).toBeDisabled();
  await dialog.getByRole("radio", { name: "장애" }).check();
  await dialog.getByLabel("끝나는 시각").fill(await later(page, 7_200));
  await dialog.getByLabel("제목").fill("Rooms are slow");
  await dialog.getByLabel("본문").fill("We are on it.\nBack soon.");
  await dialog.getByRole("radio", { name: /한국어/ }).check();
  await dialog.getByLabel("제목").fill("방이 느립니다");
  await dialog.getByLabel("본문").fill("확인 중입니다.");
  await expect(dialog.getByRole("region", { name: "미리보기" })).toContainText(
    "방이 느립니다",
  );
  await dialog.getByLabel("사유 코드").selectOption("incident_response");
  await shot(page, "22-notice-dialog");
  await publish.click();
  await expect(dialog).toBeHidden();
  const slow = page.getByRole("row").filter({ hasText: "Rooms are slow" });
  await expect(slow).toContainText("게시 중");
  await expect(slow).toContainText("장애");
  await expect(slow).toContainText("2개 언어");
  await expect(slow).toContainText("첫 관리자");
  await slow.getByRole("button", { name: "Rooms are slow 공지 철회" }).click();
  await dialog.getByLabel("사유 코드").selectOption("issued_in_error");
  await dialog.getByRole("button", { name: "공지 철회" }).click();
  await expect(slow).toContainText("철회됨");
  await expect(slow.getByRole("button")).toHaveCount(0);

  await open(page, "점검");
  await expect(
    page.getByRole("region", { name: "현재 상태" }).getByText("열림"),
  ).toBeVisible();
  await page.getByRole("button", { name: "점검 예약" }).click();
  await dialog.getByRole("radio", { name: "시각 지정" }).check();
  await dialog.getByLabel("시작 시각").fill(await later(page, 1_800));
  await dialog.getByLabel("끝나는 시각").fill(await later(page, 1_860));
  await dialog.getByLabel("제목").fill("Maintenance");
  await dialog.getByLabel("본문").fill("Back within the hour.");
  await dialog.getByLabel("사유 코드").selectOption("planned_maintenance");
  const schedule = dialog.getByRole("button", { name: "점검 예약" });
  await expect(dialog.getByText(/5분에서 24시간/)).toBeVisible();
  await expect(schedule).toBeDisabled();
  await dialog.getByLabel("끝나는 시각").fill(await later(page, 5_400));
  await checkIfAsked(page);
  await expect(schedule).toBeEnabled();
  await schedule.click();
  await expect(dialog).toBeHidden();
  const planned = page.getByRole("row").filter({ hasText: "계획 점검" });
  await expect(planned).toContainText("예정");
  await expect(planned).toContainText("첫 관리자");
  await shot(page, "23-maintenance");
  await planned.getByRole("button", { name: /점검 취소/ }).click();
  await dialog.getByLabel("사유 코드").selectOption("issued_in_error");
  await checkIfAsked(page);
  await dialog.getByRole("button", { name: "점검 취소" }).click();
  await expect(planned).toContainText("취소됨");

  await open(page, "기능 스위치");
  const bots = page.getByRole("row").filter({ hasText: "봇 채우기" });
  await expect(bots).toContainText("켜짐");
  await expect(bots).toContainText("바뀐 적 없음");
  await bots.getByRole("button", { name: "봇 채우기 끄기" }).click();
  await expect(dialog).toContainText("10초가 지나도 봇을 넣지 않고");
  await dialog.getByLabel("사유 코드").selectOption("incident_response");
  await checkIfAsked(page);
  await dialog.getByRole("button", { name: "끄기", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(bots).toContainText("꺼짐");
  await expect(bots).toContainText("장애 대응");
  await shot(page, "24-switches");
  await bots.getByRole("button", { name: "봇 채우기 켜기" }).click();
  await dialog.getByLabel("사유 코드").selectOption("issued_in_error");
  await checkIfAsked(page);
  await dialog.getByRole("button", { name: "켜기", exact: true }).click();
  await expect(bots).toContainText("켜짐");

  await open(page, "감사 로그");
  const log = page.locator("tbody");
  for (const action of [
    "notice.publish",
    "notice.withdraw",
    "maintenance.schedule",
    "maintenance.cancel",
    "switch.set",
  ])
    await expect(log).toContainText(action);
  await expect(log).toContainText("장애 대응");
  // Each command the stand-in game server kept a receipt for has its succeeded audit. Those of
  // the last minute are not compared yet, so the count depends on how fast this run went.
  const matched = page
    .getByRole("region", { name: "감사 대조 · 최근 7일" })
    .getByRole("group", { name: "일치" });
  await expect(matched).toHaveText(
    /^일치(대조할 명령 없음|100%receipt \d+건 · 성공 감사 \d+건)$/,
  );
});

test("reports are decided without naming the reporter, and rooms and matches are acted on live", async () => {
  const { page } = owner;
  const dialog = page.getByRole("dialog");
  // The result notice; a list reading again also says so while it waits.
  const status = page.getByRole("status").filter({ hasNotText: "불러오는 중" });
  // The tests before used up the hour's thirty commands; an hour later the owner signs in again.
  await skip(page, 3_601);
  await signIn(owner);
  await expect(page.getByRole("navigation")).toBeVisible();
  // The badge is read in the background, so the owner's idle time is not extended by it.
  await expect(
    page.getByRole("navigation").getByRole("link", { name: /^신고 큐/ }),
  ).toHaveAccessibleName("신고 큐 미처리 신고 3건, 40시간 넘은 신고 1건");
  await open(page, "신고 큐");
  await expect(page.getByRole("tab", { name: "미처리 3" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  const summary = page.getByRole("region", { name: "신고 요약" });
  await expect(summary).toContainText("40시간 넘은 미처리1");
  await expect(
    summary.getByRole("group", { name: "처리 시간 p90 · 30일" }),
  ).toHaveText("처리 시간 p90 · 30일—30일 안에 처리한 신고 없음");
  const rows = page.locator("tbody tr");
  await expect(rows).toHaveText([
    /42시간.*부적절한 닉네임.*초보는나가라.*“초보는나가라”.*매치/,
    /27시간.*부적절한 방 이름.*쿼카.*“느림보 출입금지 방”.*방/,
    /4시간.*부적절한 플레이.*초보는나가라.*—/,
  ]);
  await expect(rows.first().locator(".overdue")).toHaveCount(1);
  // The reporters, 밤하늘지뢰 and 쿼카, are never named as reporters.
  await expect(rows.nth(0)).not.toContainText("쿼카");
  await expect(rows.nth(2)).not.toContainText("밤하늘지뢰");
  await shot(page, "25-report-queue");

  // A room report: the room name is reset first, then the report is closed.
  await page
    .getByRole("button", { name: "쿼카 · 부적절한 방 이름 신고 조치" })
    .click();
  await expect(
    dialog.getByRole("radio", { name: "방 이름 초기화" }),
  ).toBeChecked();
  await expect(dialog.getByLabel("사유 코드")).toHaveValue(
    "offensive_room_name",
  );
  await shot(page, "26-report-action");
  await dialog.getByRole("button", { name: "조치하고 처리" }).click();
  await expect(status).toHaveText("신고를 처리했습니다.");

  // A nickname report: the nickname is reset, and the target's other report shows that.
  await page
    .getByRole("button", { name: "초보는나가라 · 부적절한 닉네임 신고 조치" })
    .click();
  await expect(
    dialog.getByRole("radio", { name: "닉네임 초기화" }),
  ).toBeChecked();
  await dialog.getByRole("button", { name: "조치하고 처리" }).click();
  await expect(status).toHaveText("신고를 처리했습니다.");
  await expect(rows).toHaveText([/4시간.*부적절한 플레이.*닉네임 없음/]);

  await page
    .getByRole("button", { name: "닉네임 없음 · 부적절한 플레이 신고 기각" })
    .click();
  await dialog.getByLabel("기각 사유").selectOption("insufficient_evidence");
  await dialog.getByRole("button", { name: "기각", exact: true }).click();
  await expect(status).toHaveText("신고를 처리했습니다.");
  await expect(page.getByText("해당하는 신고가 없습니다.")).toBeVisible();
  // The three decisions now give a figure; the oldest waited about 43 hours.
  await expect(
    summary.getByRole("group", { name: "처리 시간 p90 · 30일" }),
  ).toContainText(/^처리 시간 p90 · 30일4\d시간 \d+분처리 3건 · 미처리 제외$/);
  await page.getByRole("tab", { name: "전체" }).click();
  await expect(rows).toHaveText([
    /4시간.*기각 · 근거 부족.*첫 관리자/,
    /27시간.*조치 · 부적절한 방 이름.*첫 관리자/,
    /42시간.*조치 · 부적절한 닉네임.*첫 관리자/,
  ]);
  await shot(page, "27-report-all");

  // Live: the room report already renamed the waiting room after its host.
  await open(page, "실시간 방·매치");
  await page
    .getByRole("button", { name: "<b>주말 지뢰 모임</b> 이름 초기화" })
    .click();
  await dialog.getByLabel("사유 코드").selectOption("offensive_room_name");
  await dialog
    .getByRole("button", { name: "이름 초기화", exact: true })
    .click();
  await expect(status).toHaveText(/적용/);
  await expect(
    page.getByRole("cell", { name: "밤하늘지뢰", exact: true }).first(),
  ).toBeVisible();

  await page.getByRole("button", { name: "밤하늘지뢰 라운드 후 닫기" }).click();
  await expect(dialog).toContainText(
    "진행 중인 라운드가 끝나고 1분 뒤 닫힙니다",
  );
  await dialog.getByLabel("사유 코드").selectOption("abusive_play");
  await dialog
    .getByRole("button", { name: "라운드 후 닫기", exact: true })
    .click();
  await expect(status).toHaveText(/적용/);
  await expect(page.getByText("닫히는 중")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "밤하늘지뢰 라운드 후 닫기" }),
  ).toHaveCount(0);

  await page.getByRole("button", { name: "쿼카 방 닫기" }).click();
  await dialog.getByLabel("사유 코드").selectOption("offensive_room_name");
  await dialog.getByRole("button", { name: "방 닫기", exact: true }).click();
  await expect(status).toHaveText(/적용/);
  await expect(page.getByRole("button", { name: /^쿼카 / })).toHaveCount(0);
  await shot(page, "28-live-actions");

  // A void names every player and needs the last six of the ID and a fresh passkey.
  await page.getByRole("button", { name: "1f08ac 무효 종료" }).click();
  await expect(
    dialog.getByRole("list", { name: "참가자 전원" }).getByRole("listitem"),
  ).toHaveText([/밤하늘지뢰/, /쿼카/]);
  await expect(dialog).toContainText(
    "모든 참가자의 승패와 순위가 기록되지 않으며 되돌릴 수 없습니다.",
  );
  const confirm = dialog.getByRole("button", {
    name: "무효 종료",
    exact: true,
  });
  await expect(dialog).toContainText(
    "이용자에게는 보이지 않고 감사 기록에만 남습니다",
  );
  await dialog.getByLabel("사유 코드").selectOption("stuck_match");
  await checkIfAsked(page);
  await dialog.getByLabel(/매치 ID 끝 6자리/).fill("1f08ab");
  await expect(confirm).toBeDisabled();
  await dialog.getByLabel(/매치 ID 끝 6자리/).fill("1F08AC");
  await shot(page, "29-void-dialog");
  // The server checks the passkey's age itself, whatever the page believes.
  await skip(page, 301);
  await confirm.click();
  await expect(dialog.getByRole("alert")).toHaveText(
    "패스키 확인이 만료되었습니다. 다시 확인하세요.",
  );
  await reauthenticate(page);
  await confirm.click();
  await expect(status).toHaveText("무효 종료했습니다.");
  await expect(
    page.getByRole("button", { name: "1f08ac 무효 종료" }),
  ).toHaveCount(0);

  // The other match ends on its own while the owner is typing.
  await page.getByRole("button", { name: "4b7d93 무효 종료" }).click();
  await dialog.getByLabel("사유 코드").selectOption("abusive_play");
  await checkIfAsked(page);
  await dialog.getByLabel(/매치 ID 끝 6자리/).fill("4b7d93");
  const ended = await page.request.post(
    "/__fixture/matches/9c2e71a0-1b2c-4d3e-8f40-5a6b7c4b7d93/end",
  );
  expect(ended.status()).toBe(204);
  await confirm.click();
  await expect(status).toHaveText(
    "이미 종료된 매치입니다. 저장된 결과는 바뀌지 않았습니다.",
  );

  await open(page, "감사 로그");
  const log = page.locator("tbody");
  for (const action of [
    "report.resolve",
    "room.reset_name",
    "room.close",
    "match.void",
  ])
    await expect(log).toContainText(action);
  await expect(log).toContainText("근거 부족");
  await expect(log).toContainText("진행 불가");
  // A reporter is never named, not even in the audit log.
  expect(await log.innerText()).not.toMatch(/reporter/);
});

test("an unattended session ends after thirty minutes", async () => {
  const { page } = owner;
  await skip(page, 1_801);
  // A screen the last test did not end on, so opening it asks the server.
  await open(page, "작업 현황");
  await expect(
    page.getByText("세션이 끝났습니다. 다시 로그인하세요."),
  ).toBeVisible();
  await expect(page.locator("table")).toHaveCount(0);
});
