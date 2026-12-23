import { test, expect, type BrowserContext, type Page } from "@playwright/test";
import { readFile } from "node:fs/promises";
type Approve = (context: BrowserContext) => Promise<void>;
type Login = (page: Page, nickname: string) => Promise<void>;

async function messages(locale: string): Promise<Record<string, string>> {
  return JSON.parse(
    await readFile(
      new URL(
        `../../../apps/web/src/locales/${locale}/common.json`,
        import.meta.url,
      ),
      "utf8",
    ),
  );
}

export function registerRestrictionTests(approve: Approve, login: Login) {
  test("a suspended account learns why at 360px in Korean, moves by keyboard, and plays again once lifted", async ({
    browser,
  }) => {
    test.setTimeout(120000); // Real OAuth fixture, HTTPS proxy and PostgreSQL on every step.
    const context = await browser.newContext({
      baseURL: "https://localhost:8443",
      ignoreHTTPSErrors: true,
      viewport: { width: 360, height: 780 },
    });
    try {
      await approve(context);
      const page = await context.newPage();
      const nickname = `Held${Date.now().toString(36).slice(-6)}`;
      await login(page, nickname);
      const ko = await messages("ko");
      const suspension = (lift: boolean) =>
        page.request.post("/__fixture/suspension", {
          data: { nickname, days: lift ? null : 3, lift },
        });
      expect((await suspension(false)).status()).toBe(200);

      // Quick match: the lobby refuses the queue and the screen says why.
      await page.goto("/ko/queue");
      await page.getByRole("button", { name: ko["queue.find"] }).click();
      const notice = page.getByRole("region", {
        name: ko["restriction.title"],
      });
      await expect(notice).toBeVisible();
      const [, after] = ko["restriction.until"].split("{{end}}");
      await expect(notice.getByRole("alert")).toContainText(after!.trim());
      await expect(notice.locator("dd")).toHaveText([
        ko["restriction.kind.play_suspension"],
        /\d/,
        ko["restriction.reason.abusive_play"],
      ]);
      await expect(notice).not.toContainText(/op_|memo|운영자/);
      await expect(page.getByText(ko["queue.error"])).toHaveCount(0);
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth - window.innerWidth,
        ),
      ).toBeLessThanOrEqual(0);
      const links = notice.getByRole("link");
      await expect(links).toHaveText([
        ko["restriction.practice"],
        ko["me.title"],
        ko["terms"],
      ]);
      await links.nth(0).focus();
      await page.keyboard.press("Tab");
      await expect(links.nth(1)).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(links.nth(2)).toBeFocused();
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Shift+Tab");
      await expect(links.nth(0)).toBeFocused();

      // Official daily: the start is refused the same way, with no board.
      await page.goto("/ko/daily/official");
      await page.getByRole("button", { name: ko["official.start"] }).click();
      await page
        .getByRole("dialog")
        .getByRole("button", { name: ko["official.confirmStart"] })
        .click();
      await expect(notice).toBeVisible();
      await expect(page.getByText(ko["official.unavailable"])).toHaveCount(0);
      await expect(page.getByRole("grid")).toHaveCount(0);
      await links.nth(0).focus();
      await page.keyboard.press("Enter");
      await expect(page).toHaveURL(/\/ko\/practice$/);

      // Lifted: the same entries work again without signing in anew.
      expect((await suspension(true)).status()).toBe(200);
      await page.goto("/ko/daily/official");
      await page.getByRole("button", { name: ko["official.start"] }).click();
      await page
        .getByRole("dialog")
        .getByRole("button", { name: ko["official.confirmStart"] })
        .click();
      await expect(page.getByRole("grid")).toBeVisible();
      await expect(notice).toHaveCount(0);
    } finally {
      await context.close();
    }
  });
}
