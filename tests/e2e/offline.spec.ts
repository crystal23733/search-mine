import { test as base, expect } from "@playwright/test";
import {
  createWorkerUpdateServer,
  type WorkerUpdateServer,
} from "./helpers/worker-update-server";
import { observeWorkerUpdate } from "./helpers/worker-update-probe";
import { readFileSync, mkdirSync } from "node:fs";
import type { DailyStep } from "../../packages/protocol/src/index";
const test = base.extend<{ workerUpdate: WorkerUpdateServer }>({
  workerUpdate: async ({ browserName, context, page }, use, info) => {
    expect(browserName).toBe("chromium");
    const server = await createWorkerUpdateServer();
    try {
      const attach = await observeWorkerUpdate(context, page, server.origin);
      try {
        await use(server);
      } finally {
        await attach(info);
      }
    } finally {
      await server.close();
    }
  },
});
const daily = JSON.parse(
  readFileSync(
    new URL("../fixtures/native-wasm.json", import.meta.url),
    "utf8",
  ),
).daily as { events: Array<{ input: string; expected: DailyStep }> };
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("liar.tutorial.v1", '"skipped"'),
  );
});
test("prepared idle document blocks link input before ACK and restores focus after release in eight languages", async ({
  page,
}) => {
  test.setTimeout(60_000);
  for (const locale of ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"]) {
    await page.goto(`/${locale}/settings`);
    await expect
      .poll(
        () => page.evaluate(() => Boolean(navigator.serviceWorker.controller)),
        { timeout: 10_000 },
      )
      .toBe(true);
    const language = page.locator("header select");
    await language.focus();
    const link = page.locator("header a.brand"),
      box = await link.boundingBox();
    expect(box).not.toBeNull();
    const before = page.url();
    const acknowledged = await page.evaluate(
      () =>
        new Promise<boolean>((resolve) => {
          const channel = new MessageChannel();
          channel.port1.onmessage = (event) => {
            channel.port1.close();
            channel.port2.close();
            resolve(event.data === true);
          };
          // UI contract injection only; normal lifecycle/reload tests use actual worker messages.
          navigator.serviceWorker.dispatchEvent(
            new MessageEvent("message", {
              source: navigator.serviceWorker.controller,
              data: { type: "prepare", token: "input-barrier-contract" },
              ports: [channel.port2],
            }),
          );
        }),
    );
    expect(acknowledged).toBe(true);
    const modal = page.locator("dialog.update-interaction");
    await expect(modal).toBeVisible();
    expect(await modal.evaluate((element) => element.matches(":modal"))).toBe(
      true,
    );
    const coverage = await modal.evaluate((element) => {
      const rect = element.getBoundingClientRect();
      return {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
        width: innerWidth,
        height: innerHeight,
      };
    });
    expect(coverage.left).toBeLessThanOrEqual(0);
    expect(coverage.top).toBeLessThanOrEqual(0);
    expect(coverage.right).toBeGreaterThanOrEqual(coverage.width);
    expect(coverage.bottom).toBeGreaterThanOrEqual(coverage.height);
    const messages = JSON.parse(
      readFileSync(
        new URL(
          `../../apps/web/src/locales/${locale}/common.json`,
          import.meta.url,
        ),
        "utf8",
      ),
    );
    await expect(modal).toHaveAccessibleName(messages["offline.applying"]);
    await page.mouse.click(box!.x + box!.width / 2, box!.y + box!.height / 2);
    await page.keyboard.press("Escape");
    await expect(modal).toBeVisible();
    expect(page.url()).toBe(before);
    await page.evaluate(() =>
      navigator.serviceWorker.dispatchEvent(
        new MessageEvent("message", {
          source: navigator.serviceWorker.controller,
          data: { type: "release", token: "other" },
        }),
      ),
    );
    await expect(modal).toBeVisible();
    await page.evaluate(() =>
      navigator.serviceWorker.dispatchEvent(
        new MessageEvent("message", {
          source: navigator.serviceWorker.controller,
          data: { type: "release", token: "input-barrier-contract" },
        }),
      ),
    );
    await expect(modal).toHaveCount(0);
    await expect(language).toBeFocused();
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
  }
});
test("production precaches public WASM and all locales; offline reload starts a real daily without creating an account", async ({
  page,
  context,
}, info) => {
  test.setTimeout(60_000);
  await page.goto("/en/settings");
  await expect
    .poll(
      () => page.evaluate(() => Boolean(navigator.serviceWorker.controller)),
      { timeout: 10_000 },
    )
    .toBe(true);
  const cache = await page.evaluate(async () => {
    const keys = await caches.keys();
    return (
      await Promise.all(
        keys.map(async (key) =>
          (await (await caches.open(key)).keys()).map((request) => request.url),
        ),
      )
    ).flat();
  });
  expect(cache.some((url) => url.includes("liar_wasm_bg.wasm"))).toBe(true);
  expect(
    cache.filter((value) => {
      const url = new URL(value);
      // Public code such as local-session-*.js is not an authenticated API response.
      return (
        url.origin !== new URL(page.url()).origin ||
        /(?:^|\/)(?:api|auth|oauth|session)(?:\/|$)/.test(
          decodeURIComponent(url.pathname),
        ) ||
        [...url.searchParams.keys()].some((key) =>
          /^(?:code|state|nonce|csrf|session(?:_id|_revision)?|credential|token|access_token|refresh_token)$/i.test(
            key,
          ),
        )
      );
    }),
  ).toEqual([]);
  await context.setOffline(true);
  for (const locale of ["en", "ko", "ja", "zh-CN", "es", "pt-BR", "de", "fr"]) {
    await page.goto(`/${locale}/settings`);
    await expect(page.locator("html")).toHaveAttribute("lang", locale);
    await expect(page.locator("header select")).toHaveValue(locale);
  }
  await page.goto("/en/daily");
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  await expect(page.getByTestId("own-progress")).not.toHaveText("0 / 216");
  await expect(
    page.getByText(
      "Offline: cached local play is available. Online matches and official records require a connection.",
    ),
  ).toBeVisible();
  if (process.env.LIAR_CAPTURE_DESIGN === "1") {
    mkdirSync(".tmp/screenshots", { recursive: true });
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.screenshot({
      path: `.tmp/screenshots/14-offline-${info.project.name}.png`,
      fullPage: true,
    });
  }
  await page.goto("/en/practice");
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  await expect(page.getByTestId("bot-progress")).toBeVisible();
});
test("offline completion atomically survives reload with a pending replay; settings clear both after confirmation", async ({
  page,
  context,
}, info) => {
  test.setTimeout(60_000);
  await page.clock.setFixedTime(new Date("2026-10-07T12:00:00Z"));
  await page.goto("/en/settings");
  await expect(
    page.getByText("Public local play assets are cached on this device."),
  ).toBeVisible();
  await context.setOffline(true);
  await page.goto("/en/daily");
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  await expect(page.getByRole("grid")).toHaveAttribute(
    "aria-readonly",
    "false",
  );
  for (const event of daily.events) {
    const action = JSON.parse(event.input).action;
    await page.locator(`[data-cell="${action.cell}"]`).press("Enter");
    await expect(page.locator(`[data-cell="${action.cell}"]`)).toHaveAttribute(
      "data-state",
      "safe",
    );
  }
  await expect(page.getByText("First local completion saved.")).toBeVisible();
  await page.reload();
  await expect(page.locator(".daily-records li")).toHaveCount(1);
  await page.goto("/en/settings");
  await expect(page.getByText("Pending local results: 1")).toBeVisible();
  if (process.env.LIAR_CAPTURE_DESIGN === "1") {
    mkdirSync(".tmp/screenshots", { recursive: true });
    await page.screenshot({
      path: `.tmp/screenshots/14-settings-${info.project.name}.png`,
      fullPage: true,
    });
  }
  const before = await page.evaluate(async () => {
    const request = indexedDB.open("liar.daily.v1");
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      request.onsuccess = () => resolve(request.result);
      request.onerror = reject;
    });
    const tx = db.transaction("pending");
    const get = tx.objectStore("pending").getAll();
    const rows = await new Promise<unknown[]>((resolve, reject) => {
      get.onsuccess = () => resolve(get.result);
      get.onerror = reject;
    });
    db.close();
    return rows;
  });
  expect(before).toHaveLength(1);
  expect(before[0]).toMatchObject({ status: "unverified", replay: { v: 1 } });
  expect(JSON.stringify(before)).not.toMatch(
    /account|nickname|email|password|verified_at/,
  );
  await page
    .getByRole("button", { name: "Delete local records", exact: true })
    .click();
  await expect(
    page.getByRole("dialog", { name: "Delete local records" }),
  ).toBeVisible();
  await page
    .getByRole("button", { name: "Delete records", exact: true })
    .click();
  await expect(page.getByText("Pending local results: 0")).toBeVisible();
  await page.reload();
  await expect(page.getByText("Pending local results: 0")).toBeVisible();
  await page.goto("/en/daily");
  await expect(page.locator(".daily-records li")).toHaveCount(0);
});
test("concurrent link input cannot strand a two-tab idle update", async ({
  page,
  context,
  workerUpdate,
}) => {
  test.setTimeout(60_000);
  await page.goto(`${workerUpdate.origin}/en/settings`);
  await expect(
    page.getByText("Public local play assets are cached on this device."),
  ).toBeVisible();
  const other = await context.newPage();
  await other.goto(`${workerUpdate.origin}/en/settings`);
  for (const tab of [page, other])
    await expect
      .poll(() =>
        tab.evaluate(() => navigator.serviceWorker.controller?.scriptURL),
      )
      .toBe(`${workerUpdate.origin}/service-worker.js`);
  const box = await other.locator("header a.brand").boundingBox();
  expect(box).not.toBeNull();
  workerUpdate.advance();
  await page.evaluate(async () => {
    await (await navigator.serviceWorker.getRegistration("/"))!.update();
  });
  await expect(
    page.getByRole("button", { name: "Apply update" }),
  ).toBeEnabled();
  await Promise.all([
    page.waitForEvent("load", { timeout: 10000 }),
    other.waitForEvent("load", { timeout: 10000 }),
    (async () => {
      const input = (async () => {
        for (let i = 0; i < 8; i++)
          await other.mouse.click(
            box!.x + box!.width / 2,
            box!.y + box!.height / 2,
          );
      })();
      await page.getByRole("button", { name: "Apply update" }).click();
      await input;
    })(),
  ]);
  for (const tab of [page, other]) {
    await expect
      .poll(() =>
        tab.evaluate(() => sessionStorage.getItem("offline-test-boots")),
      )
      .toBe("2");
    await expect(tab.locator("dialog.update-interaction")).toHaveCount(0);
  }
});
test("two-tab update cannot interrupt a game; idle update reloads both, cache deletion is scoped and can be re-enabled", async ({
  page,
  context,
  workerUpdate,
}) => {
  test.setTimeout(60_000);
  await page.goto(`${workerUpdate.origin}/en/settings`);
  await expect(
    page.getByText("Public local play assets are cached on this device."),
  ).toBeVisible();
  const other = await context.newPage();
  await other.goto(`${workerUpdate.origin}/en/daily`);
  await expect(other.getByRole("gridcell")).toHaveCount(256);
  const progress = await other.getByTestId("own-progress").textContent();
  for (const tab of [page, other])
    await expect
      .poll(() =>
        tab.evaluate(() => navigator.serviceWorker.controller?.scriptURL),
      )
      .toBe(`${workerUpdate.origin}/service-worker.js`);
  workerUpdate.advance();
  await page.evaluate(async () => {
    await (await navigator.serviceWorker.getRegistration("/"))!.update();
  });
  await expect(
    page.getByRole("button", { name: "Apply update" }),
  ).toBeVisible();
  await expect(
    other.getByRole("button", { name: "Apply update" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Apply update" }).click();
  await expect(
    page.getByText(
      "The operation could not finish. Another tab may be playing, or storage may be unavailable. Try again from home.",
    ),
  ).toBeVisible();
  await expect(other.getByTestId("own-progress")).toHaveText(progress!);
  expect(
    await other.evaluate(() => sessionStorage.getItem("offline-test-boots")),
  ).toBe("1");
  await other.getByRole("link", { name: "Home", exact: true }).click();
  await expect(other.getByRole("gridcell")).toHaveCount(0);
  // Route removal precedes the game effect's release of its activity hold.
  await expect(
    other.getByRole("button", { name: "Apply update" }),
  ).toBeEnabled();
  await expect(
    page.getByRole("button", { name: "Apply update" }),
  ).toBeEnabled();
  await Promise.all([
    page.waitForEvent("load", { timeout: 10000 }),
    other.waitForEvent("load", { timeout: 10000 }),
    page.getByRole("button", { name: "Apply update" }).click(),
  ]);
  await expect
    .poll(() =>
      page.evaluate(() => sessionStorage.getItem("offline-test-boots")),
    )
    .toBe("2");
  await expect
    .poll(() =>
      other.evaluate(() => sessionStorage.getItem("offline-test-boots")),
    )
    .toBe("2");
  await expect(
    page.getByText("Public local play assets are cached on this device."),
  ).toBeVisible();
  await page.evaluate(async () => {
    await (
      await caches.open("unrelated-app-cache")
    ).put("/unrelated", new Response("retain"));
  });
  await expect
    .poll(() =>
      page.evaluate(
        async () =>
          !(await navigator.serviceWorker.getRegistration("/"))?.installing,
      ),
    )
    .toBe(true);
  await page.getByRole("button", { name: "Delete offline cache" }).click();
  await expect(
    page.getByText("Offline cache is disabled on this device."),
  ).toBeVisible();
  await expect
    .poll(() =>
      page.evaluate(
        async () => (await navigator.serviceWorker.getRegistrations()).length,
      ),
    )
    .toBe(0);
  expect(await page.evaluate(() => caches.keys())).toEqual([
    "unrelated-app-cache",
  ]);
  expect(
    await other.evaluate(() => localStorage.getItem("liar.cache.disabled.v1")),
  ).toBe("true");
  await page.reload();
  await expect(
    page.getByText("Offline cache is disabled on this device."),
  ).toBeVisible();
  await page.getByRole("button", { name: "Prepare offline cache" }).click();
  await expect(
    page.getByText("Public local play assets are cached on this device."),
  ).toBeVisible();
  await context.route("**/api/cache-probe", (route) =>
    route.fulfill({ status: 200, body: '{"private":"do-not-cache"}' }),
  );
  await page.evaluate(() =>
    fetch("/api/cache-probe", { credentials: "include" }).then((reply) =>
      reply.text(),
    ),
  );
  const privateEntries = await page.evaluate(async () =>
    (
      await Promise.all(
        (await caches.keys()).map(async (key) =>
          (await (await caches.open(key)).keys()).map((row) => row.url),
        ),
      )
    )
      .flat()
      .filter((url) => url.includes("/api/")),
  );
  expect(privateEntries).toEqual([]);
  await other.close();
});
test("a fresh uncached offline navigation fails explicitly; denied SW registration keeps local play operable", async ({
  page,
  context,
}) => {
  await context.setOffline(true);
  await expect(page.goto("/en/daily")).rejects.toThrow();
  await context.setOffline(false);
  await page.addInitScript(() => {
    navigator.serviceWorker.register = () => Promise.reject(Error("denied"));
  });
  await page.goto("/en/daily");
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  await expect(
    page.getByText(
      "The operation could not finish. Another tab may be playing, or storage may be unavailable. Try again from home.",
    ),
  ).toBeVisible();
  expect(
    await page.evaluate(() => navigator.serviceWorker.controller),
  ).toBeNull();
});

test("the installed worker precaches the real graphic textures for offline play", async ({
  page,
  context,
}) => {
  await page.goto("/en/");
  await expect
    .poll(
      () => page.evaluate(() => Boolean(navigator.serviceWorker.controller)),
      { timeout: 15000 },
    )
    .toBe(true);
  const paths = [
    "tile-closed",
    "tile-open",
    "flag-yellow",
    "mine",
    "fx-explosion",
    "fx-attack",
    "fx-reflect",
  ].map((name) => `/art/signal-mines/${name}.webp`);
  await context.setOffline(true);
  const loaded = await page.evaluate(
    async (urls) =>
      Promise.all(
        urls.map(async (url) => {
          const response = await fetch(url);
          return response.ok && (await response.blob()).type === "image/webp";
        }),
      ),
    paths,
  );
  expect(loaded).toEqual(paths.map(() => true));
});
