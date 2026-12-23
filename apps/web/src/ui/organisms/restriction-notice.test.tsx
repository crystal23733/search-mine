import { cleanup, render, screen, within } from "@testing-library/preact";
import { afterEach, expect, test } from "vitest";
import { dailyTestPorts } from "../../../test/daily-ports";
import { createI18n } from "../../services/i18n";
import { LOCALES, type Locale } from "../../services/locale";
import { createLearning } from "../../services/learning";
import { createNavigation } from "../../services/navigation";
import { createPreferences } from "../../services/preferences";
import type { AppServices } from "../../services/ports";
import { endText } from "../../services/restriction";
import { Ui } from "../context";
import { RestrictionNotice } from "./RestrictionNotice";

afterEach(cleanup);

async function show(
  locale: Locale,
  restriction: Parameters<typeof RestrictionNotice>[0]["restriction"],
) {
  const i18n = await createI18n(locale);
  const services: AppServices = {
    ...dailyTestPorts(),
    i18n,
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning: createLearning(),
    practiceCore: async () => {
      throw Error();
    },
    trainingCore: async () => {
      throw Error();
    },
    boardRenderer: async () => {
      throw Error();
    },
  };
  const t = (
    key: Parameters<typeof i18n.t>[1],
    data?: Record<string, string | number>,
  ) => i18n.t(locale, key, data);
  render(
    <Ui.Provider
      value={{
        locale,
        services,
        preferences: services.preferences.read(),
        selectLocale: () => {},
        t,
      }}
    >
      <RestrictionNotice restriction={restriction} />
    </Ui.Provider>,
  );
  return t;
}

test.each(LOCALES)(
  "%s: kind, end and reason in the player's language, with the places that still work",
  async (locale) => {
    const ends = 1_800_000_000;
    const t = await show(locale, {
      kind: "play_suspension",
      ends_at: ends,
      reason: "offensive_nickname",
    });
    const notice = screen.getByRole("region", { name: t("restriction.title") });
    const end = endText(locale, ends)!;
    expect(within(notice).getByRole("alert").textContent).toBe(
      t("restriction.until", { end }),
    );
    const terms = [...notice.querySelectorAll("dt")].map((n) => n.textContent);
    const values = [...notice.querySelectorAll("dd")].map((n) => n.textContent);
    expect(terms).toEqual([
      t("restriction.kind"),
      t("restriction.ends"),
      t("restriction.reason"),
    ]);
    expect(values).toEqual([
      t("restriction.kind.play_suspension"),
      end,
      t("restriction.reason.offensive_nickname"),
    ]);
    const links = within(notice)
      .getAllByRole("link")
      .map((link) => link.getAttribute("href"));
    expect(links).toEqual([
      `/${locale}/practice`,
      `/${locale}/me`,
      `/${locale}/terms`,
    ]);
    expect(notice.textContent).not.toMatch(/\{\{|operator|op_|memo/i);
  },
);

test("a suspension without an end says it lasts until lifted, and every reason has its own words", async () => {
  const reasons = [
    "offensive_nickname",
    "offensive_room_name",
    "abusive_play",
    "cheating_suspected",
  ] as const;
  const seen = new Set<string>();
  for (const reason of reasons) {
    const t = await show("ko", {
      kind: "play_suspension",
      ends_at: null,
      reason,
    });
    const notice = screen.getByRole("region", { name: t("restriction.title") });
    expect(within(notice).getByRole("alert").textContent).toBe(
      t("restriction.permanent"),
    );
    const values = [...notice.querySelectorAll("dd")].map((n) => n.textContent);
    expect(values[1]).toBe("해제 전까지");
    seen.add(values[2]!);
    cleanup();
  }
  expect(seen.size).toBe(4);
});
