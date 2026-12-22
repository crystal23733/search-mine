import { expect, test } from "@playwright/test";
import { mkdirSync } from "node:fs";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("liar.tutorial.v1", '"skipped"'),
  );
});

test("artwork loads on the responsive home and actual practice board", async ({
  page,
}, info) => {
  await page.goto("/ko/");
  const hero = page.locator(".hero-art img");
  await expect(hero).toBeVisible();
  await expect
    .poll(() => hero.evaluate((image: HTMLImageElement) => image.naturalWidth))
    .toBeGreaterThan(0);
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  if (process.env.LIAR_CAPTURE_DESIGN) {
    mkdirSync(".tmp/screenshots", { recursive: true });
    await page.screenshot({
      path: `.tmp/screenshots/signal-home-${info.project.name}.png`,
      fullPage: true,
    });
  }
  await page.goto("/ko/practice");
  await expect(page.getByRole("grid")).toHaveAttribute(
    "data-renderer",
    "pixi",
    { timeout: 20000 },
  );
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  await expect(page.locator("canvas")).toHaveAttribute("aria-hidden", "true");
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  if (process.env.LIAR_CAPTURE_DESIGN) {
    await page.screenshot({
      path: `.tmp/screenshots/signal-match-${info.project.name}.png`,
      fullPage: true,
    });
  }
});

test("a blocked art texture preserves the readable DOM board", async ({
  page,
}) => {
  await page.route("**/art/signal-mines/tile-closed.webp", (route) =>
    route.abort(),
  );
  await page.goto("/en/practice");
  const grid = page.getByRole("grid");
  await expect(grid).toHaveAttribute("data-renderer", "dom", {
    timeout: 20000,
  });
  await expect(page.getByRole("gridcell")).toHaveCount(256);
  const cell = page.getByRole("gridcell").first();
  await cell.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("gridcell").nth(1)).toBeFocused();
});
