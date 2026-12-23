import { pwaInstallationTests } from "./helpers/pwa-installation";
import { test, expect, type BrowserContext, type Page } from "@playwright/test";
import { randomUUID } from "node:crypto";
import { mkdir, readFile } from "node:fs/promises";
import { registerOnlineQuickTests } from "./helpers/online-quick";
import { registerOnlineFriendsTests } from "./helpers/online-friends";
import { registerMultiplayerRoomTests } from "./helpers/multiplayer-rooms";
import { registerMultiplayerIntegrationTest } from "./helpers/multiplayer-integration";
import { registerOnlineReconnectTests } from "./helpers/online-reconnect";
import { registerAuthRecoveryTests } from "./helpers/auth-recovery";
import { registerOnlineRecoveryTests } from "./helpers/online-recovery";
import { registerPersonalResultTests } from "./helpers/personal-result";
import { registerLatestResultTests } from "./helpers/latest-result";
import { registerOnlineAbandonTests } from "./helpers/online-abandon";
import { registerMyInfoApiTests } from "./helpers/my-info-api";
import { registerConsentApiTests } from "./helpers/consent-api";
import { registerOptionalEventApiTests } from "./helpers/optional-event-api";
import { registerConsentControlTests } from "./helpers/consent-controls";
import { registerMyInfoTests } from "./helpers/my-info";
import { registerDailyHttpTests } from "./helpers/daily-http";
import { registerDailyTimingHttpTests } from "./helpers/daily-timing-http";
import { registerDailyClientTests } from "./helpers/daily-client";
import { registerDailyRankingsTests } from "./helpers/daily-rankings";
import { registerDailyOfficialTests } from "./helpers/daily-official";
import { registerRestrictionTests } from "./helpers/restriction";
import { registerServiceTests } from "./helpers/service";
const origin = "https://localhost:8443";
const providers = ["Google", "Apple", "Kakao", "Naver"] as const;
test.describe.configure({ mode: "serial" }); // The fixture's explicit clock control must not overlap accounts.
registerOnlineQuickTests(approve, login);
registerOnlineFriendsTests(approve, login);
registerMultiplayerRoomTests(approve, login);
registerMultiplayerIntegrationTest(approve, (page, nickname) =>
  login(page, "Google", undefined, nickname),
);
registerOnlineReconnectTests(approve, login);
registerAuthRecoveryTests(approve, login);
registerOnlineRecoveryTests(approve, login);
registerPersonalResultTests(approve, login);
registerLatestResultTests(approve, login);
registerOnlineAbandonTests(approve, login);
registerMyInfoTests(approve, login);
registerMyInfoApiTests(approve, login);
registerConsentApiTests(approve);
registerOptionalEventApiTests(approve);
registerConsentControlTests(approve);
registerDailyHttpTests(approve, login);
registerDailyTimingHttpTests(approve, login);
registerDailyClientTests(approve, login);
registerDailyRankingsTests(approve, login);
registerDailyOfficialTests(approve, login);
registerRestrictionTests(approve, (page, nickname) =>
  login(page, "Google", undefined, nickname),
);
registerServiceTests(approve, (page, nickname) =>
  login(page, "Google", undefined, nickname),
);

const invitationLocales = [
  "en",
  "ko",
  "ja",
  "zh-CN",
  "es",
  "pt-BR",
  "de",
  "fr",
];
for (const [index, locale] of invitationLocales.entries()) {
  test(`invitation keeps ${locale} through ${providers[index % 4]} and nickname/tutorial with storage denied`, async ({
    browser,
  }) => {
    const context = await browser.newContext({
      baseURL: origin,
      viewport:
        index % 2 ? { width: 390, height: 844 } : { width: 1440, height: 900 },
      ignoreHTTPSErrors: true,
    });
    try {
      await context.addInitScript(() => {
        for (const method of ["getItem", "setItem"] as const)
          Object.defineProperty(Storage.prototype, method, {
            value: () => {
              throw new DOMException("Storage denied", "SecurityError");
            },
          });
      });
      await approve(context);
      const messages = JSON.parse(
        await readFile(
          new URL(
            `../../apps/web/src/locales/${locale}/common.json`,
            import.meta.url,
          ),
          "utf8",
        ),
      ) as Record<string, string>;
      const page = await context.newPage();
      await page.goto(`/${locale}/login?return_path=friends&code=ABCD2345`);
      await expect(page.locator('meta[name="referrer"]')).toHaveAttribute(
        "content",
        "no-referrer",
      );
      await page
        .getByRole("button", {
          name: messages["auth.continue"].replace(
            "{{provider}}",
            messages[`auth.provider.${providers[index % 4].toLowerCase()}`],
          ),
        })
        .click();
      await expect(page).toHaveURL(
        `${origin}/${locale}/onboarding?return_path=friends&code=ABCD2345`,
      );
      await page.getByRole("textbox").fill(`Guest${index}`);
      await page
        .getByRole("button", {
          name: messages[index % 2 ? "auth.tutorial" : "auth.skip"],
        })
        .click();
      if (index % 2) {
        await expect(page).toHaveURL(new RegExp(`/${locale}/tutorial\\?`));
        await expect
          .poll(() => new URL(page.url()).searchParams.get("code"))
          .toBe("ABCD2345");
        await page
          .getByRole("button", { name: messages["tutorial.skip"] })
          .click();
      }
      await expect(page).toHaveURL(`${origin}/${locale}/friends?code=ABCD2345`);
      expect(
        await page.evaluate(() => localStorage.length + sessionStorage.length),
      ).toBe(0);
      const account = (
        await page.request.get("/api/v1/auth/bootstrap").then((r) => r.json())
      ).account;
      expect(account.nickname).toBe(`Guest${index}`);
    } finally {
      await context.close();
    }
  });
}

test("cancelled invitation returns the consumed transaction for a fresh safe login retry", async ({
  page,
  context,
}) => {
  await approve(context, true);
  await page.goto("/en/login?return_path=friends&code=ZZZZ6789");
  await page.getByRole("button", { name: "Continue with Google" }).click();
  await expect(page).toHaveURL(
    `${origin}/en/login?error=auth_failed&return_path=friends&code=ZZZZ6789`,
  );
  await expect(page.getByRole("alert")).toBeVisible();
  await approve(context);
  await page.getByRole("button", { name: "Continue with Google" }).click();
  await expect(page).toHaveURL(
    `${origin}/en/onboarding?return_path=friends&code=ZZZZ6789`,
  );
  await page.getByRole("textbox").fill("Invited");
  await page.getByRole("button", { name: "Save and skip tutorial" }).click();
  await expect(page).toHaveURL(`${origin}/en/friends?code=ZZZZ6789`);
});
async function approve(context: BrowserContext, cancel = false) {
  const subject = randomUUID();
  await context.route(
    /^https:\/\/(accounts\.google\.com|appleid\.apple\.com|kauth\.kakao\.com|nid\.naver\.com)\//,
    async (route) => {
      const url = new URL(route.request().url());
      expect(url.searchParams.has("invite_code")).toBe(false);
      expect(url.searchParams.has("return_path")).toBe(false);
      expect(route.request().headers().referer).toBeUndefined();
      const provider =
        url.hostname === "accounts.google.com"
          ? "google"
          : url.hostname === "appleid.apple.com"
            ? "apple"
            : url.hostname === "kauth.kakao.com"
              ? "kakao"
              : "naver";
      const callback = new URL(`${origin}/api/v1/auth/${provider}/callback`);
      callback.searchParams.set("state", url.searchParams.get("state")!);
      callback.searchParams.set(
        cancel ? "error" : "code",
        cancel ? "access_denied" : `fixture-${subject}`,
      );
      if (provider === "google")
        callback.searchParams.set("iss", "https://accounts.google.com");
      await route.fulfill({
        status: 302,
        headers: { location: callback.href },
      });
    },
  );
}
async function login(
  page: Page,
  provider = "Google",
  capture?: number,
  nickname = "e\u0301探偵",
) {
  await page.goto("/en/login");
  if (capture) {
    await mkdir(".tmp/auth-layout", { recursive: true });
    await page.screenshot({
      path: `.tmp/auth-layout/login-${capture}.png`,
      fullPage: true,
    });
  }
  await page.getByRole("button", { name: `Continue with ${provider}` }).click();
  await expect(page).toHaveURL(/\/en\/onboarding\?/);
  await page.getByRole("textbox", { name: "Nickname" }).fill(nickname);
  if (capture)
    await page.screenshot({
      path: `.tmp/auth-layout/onboarding-${capture}.png`,
      fullPage: true,
    });
  await page.getByRole("button", { name: "Save and skip tutorial" }).click();
  await expect(page).toHaveURL(`${origin}/en/`);
  await page.goto("/en/me/account");
  await expect(
    page.getByRole("button", { name: "Change nickname" }),
  ).toBeVisible();
}
test("four providers work through real SQL, HTTPS cookies and authoritative Unicode nickname on desktop/mobile", async ({
  browser,
}) => {
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    for (const provider of providers) {
      const context = await browser.newContext({
        baseURL: origin,
        viewport,
        ignoreHTTPSErrors: true,
      });
      try {
        await approve(context);
        const page = await context.newPage();
        await login(
          page,
          provider,
          provider === "Google" ? viewport.width : undefined,
        );
        await expect(page.getByText("é探偵", { exact: true })).toBeVisible();
        const cookies = await context.cookies();
        const session = cookies.find((c) => c.name === "__Host-liar_session")!;
        expect(session).toMatchObject({
          httpOnly: true,
          secure: true,
          sameSite: "Lax",
          path: "/",
        });
        expect(await page.evaluate(() => document.cookie)).not.toContain(
          "__Host-liar_",
        );
        const bootstrap = await page.request.get("/api/v1/auth/bootstrap");
        expect(bootstrap.headers()["cache-control"]).toBe("no-store");
        const account = (await bootstrap.json()).account;
        expect(Object.keys(account).sort()).toEqual(["id", "nickname"]);
        expect(
          await page.evaluate(() =>
            JSON.stringify({ ...localStorage, ...sessionStorage }),
          ),
        ).not.toMatch(/csrf|fixture-|__Host-liar|password|email/);
        expect(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        ).toBe(true);
        if (provider === "Google") {
          await expect
            .poll(() =>
              page.evaluate(
                async () =>
                  (await navigator.serviceWorker.getRegistration("/"))?.active
                    ?.state,
              ),
            )
            .toBe("activated");
          const cachesUsed = await page.evaluate(async () => {
            const urls: string[] = [];
            for (const name of await caches.keys())
              for (const req of await (await caches.open(name)).keys())
                urls.push(req.url);
            return urls;
          });
          expect(
            cachesUsed.some((url) => new URL(url).pathname.startsWith("/api/")),
          ).toBe(false);
          const stored = await page.evaluate(async () => {
            const values: unknown[] = [];
            for (const info of await indexedDB.databases()) {
              if (!info.name) continue;
              const db = await new Promise<IDBDatabase>((resolve, reject) => {
                const open = indexedDB.open(info.name!);
                open.onsuccess = () => resolve(open.result);
                open.onerror = () => reject(open.error);
              });
              try {
                for (const store of db.objectStoreNames)
                  values.push(
                    await new Promise((resolve, reject) => {
                      const get = db
                        .transaction(store)
                        .objectStore(store)
                        .getAll();
                      get.onsuccess = () => resolve(get.result);
                      get.onerror = () => reject(get.error);
                    }),
                  );
              } finally {
                db.close();
              }
            }
            return JSON.stringify(values);
          });
          expect(stored).not.toMatch(
            /credential|csrf|subject|fixture-|__Host-liar/,
          );
          expect(stored).not.toContain(account.id);
          await mkdir(".tmp/auth-layout", { recursive: true });
          await page.screenshot({
            path: `.tmp/auth-layout/settings-${viewport.width}.png`,
            fullPage: true,
          });
        }
      } finally {
        await context.close();
      }
    }
  }
});
test("my account removes file routes, protects the last provider and revokes an unlinked session", async ({
  page,
  context,
}) => {
  await approve(context);
  await login(page);
  let downloads = 0;
  page.on("download", () => downloads++);
  const bootstrap = await page.request
    .get("/api/v1/auth/bootstrap")
    .then((r) => r.json());
  for (const path of [
    "/api/v1/me/export",
    "/api/v1/me/games/export",
    "/api/v1/me/games/replay",
  ]) {
    expect(
      (
        await page.request.post(path, {
          headers: { Origin: origin, "x-liar-csrf": bootstrap.csrf },
          data: {},
        })
      ).status(),
    ).toBe(404);
  }
  expect(downloads).toBe(0);
  await expect(
    page.getByRole("button", { name: "Disconnect Google" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Connect Apple" }).click();
  await expect(page).toHaveURL(`${origin}/en/me/account`);
  await expect(
    page.getByRole("button", { name: "Disconnect Apple" }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "Disconnect Apple" }).click();
  await page.getByRole("button", { name: "Disconnect and sign out" }).click();
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByText(
      "Apple connection revocation may be retried for up to 24 hours. The requested local action is already complete.",
      { exact: true },
    ),
  ).toBeVisible();
  expect(
    (await context.cookies()).some((c) => c.name === "__Host-liar_session"),
  ).toBe(false);
});

test("signing out invalidates a second tab without persisting account credentials", async ({
  page,
  context,
}) => {
  await approve(context);
  await login(page);
  const peer = await context.newPage();
  await peer.goto("/en/me/account");
  await expect(peer.getByText("é探偵", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(
    peer.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  expect(
    (await context.cookies()).some((c) => c.name === "__Host-liar_session"),
  ).toBe(false);
});

test("a cookie account switch cannot delete the account named in a stale confirmation or the new account", async ({
  page,
  context,
  browser,
}) => {
  await approve(context);
  await login(page);
  const accountA = (
    await page.request.get("/api/v1/auth/bootstrap").then((r) => r.json())
  ).account;
  const cookiesA = await context.cookies();
  await page.getByRole("button", { name: "Delete account" }).click();
  const other = await browser.newContext({
    baseURL: origin,
    ignoreHTTPSErrors: true,
  });
  try {
    await approve(other);
    const otherPage = await other.newPage();
    await login(otherPage);
    const accountB = (
      await (await otherPage.request.get("/api/v1/auth/bootstrap")).json()
    ).account;
    expect(accountB.id).not.toBe(accountA.id);
    await context.addCookies([
      (await other.cookies()).find((c) => c.name === "__Host-liar_session")!,
    ]);
    let deletions = 0;
    page.on("request", (req) => {
      if (
        req.method() === "DELETE" &&
        new URL(req.url()).pathname === "/api/v1/me"
      )
        deletions++;
    });
    await page
      .getByRole("button", { name: "Delete account permanently" })
      .click();
    await expect(
      page.getByText(
        "Check the input or refresh your account status before trying again.",
        { exact: true },
      ),
    ).toBeVisible();
    await expect(page.getByRole("dialog", { includeHidden: true })).toHaveCount(
      0,
    );
    await expect(
      page.getByRole("button", {
        name: "Delete account permanently",
        includeHidden: true,
      }),
    ).toHaveCount(0);
    expect(deletions).toBe(0);
    expect(
      (await (await otherPage.request.get("/api/v1/auth/bootstrap")).json())
        .account.id,
    ).toBe(accountB.id);
    const preserved = await browser.newContext({
      baseURL: origin,
      ignoreHTTPSErrors: true,
    });
    try {
      await preserved.addCookies(cookiesA);
      expect(
        (
          await preserved.request
            .get("/api/v1/auth/bootstrap")
            .then((r) => r.json())
        ).account.id,
      ).toBe(accountA.id);
    } finally {
      await preserved.close();
    }
  } finally {
    await other.close();
  }
});

test("the four configured login methods and private-information notice fit every locale on desktop and mobile", async ({
  browser,
}) => {
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 844 },
  ]) {
    const context = await browser.newContext({
      baseURL: origin,
      viewport,
      ignoreHTTPSErrors: true,
    });
    try {
      const page = await context.newPage();
      for (const locale of [
        "en",
        "ko",
        "ja",
        "zh-CN",
        "es",
        "pt-BR",
        "de",
        "fr",
      ]) {
        await page.goto(`/${locale}/login`);
        await expect(page.locator("html")).toHaveAttribute("lang", locale);
        await expect(page.locator(".provider-button")).toHaveCount(4);
        for (const button of await page.locator(".provider-button").all())
          await expect(button).toBeEnabled();
        await expect(page.locator(".privacy-card")).toBeVisible();
        expect(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        ).toBe(true);
      }
    } finally {
      await context.close();
    }
  }
});
test("expired authentication requires a fresh provider proof and a new explicit deletion confirmation", async ({
  page,
  context,
}) => {
  await approve(context);
  await login(page);
  await page.request.post("/__fixture/advance", { data: { seconds: 301 } });
  await page.getByRole("button", { name: "Delete account" }).click();
  await page
    .getByRole("button", { name: "Delete account permanently" })
    .click();
  await expect(
    page.getByRole("heading", { name: "Confirm your sign-in again" }),
  ).toBeVisible();
  await expect(page.getByRole("dialog")).not.toBeVisible();
  const previousDocument = await page.evaluate(() => performance.timeOrigin);
  await page.getByRole("button", { name: "Confirm with Google" }).click();
  await page.waitForFunction(
    (previous) => performance.timeOrigin !== previous,
    previousDocument,
  );
  await expect(page).toHaveURL(`${origin}/en/me/account`);
  await expect(page.getByText("é探偵", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Delete account" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete account" });
  await expect(dialog.getByRole("button", { name: "Close" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dialog).not.toBeVisible();
  await page.getByRole("button", { name: "Delete account" }).click();
  await page
    .getByRole("button", { name: "Delete account permanently" })
    .click();
  await expect(
    page.getByRole("link", { name: "Sign in", exact: true }),
  ).toBeVisible();
  expect(
    (await page.request.get("/api/v1/auth/bootstrap").then((r) => r.json()))
      .account,
  ).toBeNull();
});
test("a delayed stale bootstrap cannot erase the replacement reauthentication cookie", async ({
  page,
  context,
}) => {
  await approve(context);
  await login(page);
  const captured = await context.cookies();
  const before = captured.find(
    (cookie) => cookie.name === "__Host-liar_session",
  )!;
  const oldCookieHeader = captured
    .filter(
      (cookie) =>
        cookie.name === "__Host-liar_browser" ||
        cookie.name === "__Host-liar_session",
    )
    .map((cookie) => `${cookie.name}=${cookie.value}`)
    .join("; ");
  await page.request.post("/__fixture/advance", { data: { seconds: 301 } });
  await page.getByRole("button", { name: "Delete account" }).click();
  await page
    .getByRole("button", { name: "Delete account permanently" })
    .click();
  await expect(
    page.getByRole("heading", { name: "Confirm your sign-in again" }),
  ).toBeVisible();
  const previousDocument = await page.evaluate(() => performance.timeOrigin);
  await page.getByRole("button", { name: "Confirm with Google" }).click();
  await page.waitForFunction(
    (previous) => performance.timeOrigin !== previous,
    previousDocument,
  );
  await expect(page).toHaveURL(`${origin}/en/me/account`);
  await expect(
    page.getByRole("button", { name: "Delete account" }),
  ).toBeEnabled();
  const fresh = (await context.cookies()).find(
    (cookie) => cookie.name === "__Host-liar_session",
  )!;
  expect(Boolean(fresh) && fresh.value !== before.value).toBe(true);
  // Send the cookie captured before rotation, as a request delayed beyond the callback.
  // APIRequestContext uses the browser's real cookie jar, including response Set-Cookie.
  const late = await page.request.get("/api/v1/auth/bootstrap", {
    headers: { cookie: oldCookieHeader },
  });
  expect(late.status()).toBe(200);
  const stale = await late.json();
  expect(stale.account).toBeNull();
  expect(stale.session_revision).toBeNull();
  const denied = await page.request.get("/api/v1/me", {
    headers: { cookie: oldCookieHeader },
  });
  expect(denied.status()).toBe(401);
  const wrongProof = await page.request.post("/api/v1/auth/google/start", {
    headers: { origin, "x-liar-csrf": stale.csrf },
    data: { locale: "en", return_path: "account" },
  });
  expect(wrongProof.status()).toBe(400);
  const retained = (await context.cookies()).find(
    (cookie) => cookie.name === "__Host-liar_session",
  );
  expect(retained?.value === fresh.value).toBe(true);
  await page.reload();
  await expect(page.getByText("é探偵", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Delete account" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete account" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();
  await expect(dialog).not.toBeVisible();
  const current = await page.request
    .get("/api/v1/auth/bootstrap")
    .then((response) => response.json());
  expect(current.account).not.toBeNull();
});

test("provider cancellation and authentication outage leave guest practice usable in every locale", async ({
  page,
  context,
}) => {
  await approve(context, true);
  await page.goto("/en/login");
  await page.getByRole("button", { name: "Continue with Google" }).click();
  await expect(page).toHaveURL(/\/en\/login\?error=auth_failed/);
  await expect(page.getByRole("alert")).toBeVisible();
  await page.route("**/api/v1/auth/bootstrap", (route) =>
    route.fulfill({ status: 503 }),
  );
  for (const locale of ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"]) {
    await page.goto(`/${locale}/login`);
    await expect(page.locator("html")).toHaveAttribute("lang", locale);
    await expect(page.locator(".auth-local")).toHaveAttribute(
      "href",
      `/${locale}/practice`,
    );
    await expect(page.locator(".provider-button").first()).toBeDisabled();
    await expect(page.getByRole("alert")).toBeVisible();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
  }
});

// Production HTTPS metadata and UI contracts; synthetic events do not install the OS app.
pwaInstallationTests();
