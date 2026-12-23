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

export function registerServiceTests(approve: Approve, login: Login) {
  test("notices, maintenance and paused features reach players at 360px in their language, and stay away from play", async ({
    browser,
  }) => {
    test.setTimeout(120000); // Real OAuth fixture, HTTPS proxy and PostgreSQL on every step.
    const context = await browser.newContext({
      baseURL: "https://localhost:8443",
      ignoreHTTPSErrors: true,
      viewport: { width: 360, height: 780 },
    });
    const page = await context.newPage();
    const service = async (data: object) =>
      expect(
        (await page.request.post("/__fixture/service", { data })).status(),
      ).toBe(200);
    try {
      await approve(context);
      await service({ kind: "reset" });
      const nickname = `Note${Date.now().toString(36).slice(-6)}`;
      await login(page, nickname);
      const ko = await messages("ko");
      const ja = await messages("ja");

      // A notice in Korean and English: Korean players read Korean, others fall back to English.
      await service({ kind: "notice", minutes: 30 });
      await page.goto("/ko/");
      const banner = page.getByRole("region", { name: ko["service.title"] });
      await expect(banner).toContainText("방이 느립니다");
      await expect(banner).toContainText(ko["service.kind.incident"]);
      const summary = banner.locator("summary").first();
      await summary.focus();
      await page.keyboard.press("Enter");
      await expect(banner.getByText("확인 중입니다.")).toBeVisible();
      await expect(banner.getByRole("link")).toHaveCount(0);
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth - window.innerWidth,
        ),
      ).toBeLessThanOrEqual(0);
      await page.goto("/ja/rules");
      const english = page
        .getByRole("region", { name: ja["service.title"] })
        .locator("details");
      await expect(english).toHaveAttribute("lang", "en");
      await expect(english).toContainText("Rooms are slow");
      await page.goto("/ko/practice");
      await expect(page.getByRole("main")).toBeVisible();
      await expect(banner).toHaveCount(0);

      // A paused feature closes only its own start, with the reason next to the button.
      await service({ kind: "switch", key: "quick_match", enabled: false });
      await page.goto("/ko/queue");
      const find = page.getByRole("button", { name: ko["queue.find"] });
      await expect(find).toBeDisabled();
      await expect(
        page.getByText(ko["service.blocked.quick_match"]),
      ).toBeVisible();
      await service({ kind: "switch", key: "quick_match", enabled: true });

      // Maintenance under way closes new games; the reason and the banner say until when.
      await service({ kind: "maintenance", starts_in: 0, minutes: 10 });
      await page.goto("/ko/daily/official");
      const start = page.getByRole("button", { name: ko["official.start"] });
      await expect(start).toBeDisabled();
      const [, after] = ko["service.blocked.maintenance"].split("{{end}}");
      await expect(
        page.getByText(after!.trim(), { exact: false }),
      ).toBeVisible();
      const [before] = ko["service.maintenanceActive"].split("{{end}}");
      await expect(banner).toContainText(before!.trim());
      await page.goto("/ko/queue");
      await expect(find).toBeDisabled();

      // Back to normal: the same start works again without signing in anew.
      await service({ kind: "reset" });
      await page.goto("/ko/queue");
      await expect(find).toBeEnabled();
      await expect(banner).toHaveCount(0);
    } finally {
      await page.request.post("/__fixture/service", {
        data: { kind: "reset" },
      });
      await context.close();
    }
  });
}
