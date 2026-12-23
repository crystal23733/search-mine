import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/preact";
import { afterEach, expect, test } from "vitest";
import { App } from "../../App";
import { dailyTestPorts } from "../../../test/daily-ports";
import {
  SERVICE_NOW,
  serviceAnswer,
  serviceStatusFake,
} from "../../../test/service-status";
import { createI18n } from "../../services/i18n";
import { createLearning } from "../../services/learning";
import { LOCALES, type Locale } from "../../services/locale";
import { createNavigation } from "../../services/navigation";
import type { AppServices } from "../../services/ports";
import { createPreferences } from "../../services/preferences";
import { endText } from "../../services/restriction";

afterEach(cleanup);

const incident = {
  id: "11111111-1111-4111-8111-111111111111",
  kind: "incident" as const,
  locale: "en",
  title: "Rooms are slow",
  body: "We are on it.\nBack soon.",
  starts_at: SERVICE_NOW - 60,
  ends_at: SERVICE_NOW + 600,
};
const plan = {
  starts_at: SERVICE_NOW + 1800,
  ends_at: SERVICE_NOW + 5400,
  active: false,
};

async function show(path: string, locale: Locale = "en") {
  window.history.replaceState(null, "", `/${locale}${path}`);
  const service = serviceStatusFake();
  service.answer(serviceAnswer({ notices: [incident], maintenance: plan }));
  const services: AppServices = {
    ...dailyTestPorts(),
    service,
    i18n: await createI18n(locale),
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning: createLearning(),
    practiceCore: async () => {
      throw Error("unavailable");
    },
    trainingCore: async () => {
      throw Error("unavailable");
    },
    boardRenderer: async () => {
      throw Error("unavailable");
    },
  };
  services.learning.mark("skipped");
  render(<App services={services} />);
  const t = (key: Parameters<typeof services.i18n.t>[1], data = {}) =>
    services.i18n.t(locale, key, data);
  return { services, service, t };
}

test.each(LOCALES)(
  "%s: the banner names the kind, keeps the operator's words as text and says when maintenance comes",
  async (locale) => {
    const { t } = await show("/", locale);
    const banner = await screen.findByRole("region", {
      name: t("service.title"),
    });
    const summary = within(banner).getByText(incident.title).closest("summary");
    expect(summary?.textContent).toContain(t("service.kind.incident"));
    const notice = summary!.closest("details")!;
    expect(notice.getAttribute("lang")).toBe("en");
    expect(notice.textContent).toContain("We are on it.\nBack soon.");
    expect(within(banner).queryByRole("link")).toBeNull();
    expect(banner.getAttribute("aria-live")).toBeNull();
    expect(banner.textContent).toContain(
      t("service.maintenanceScheduled", {
        start: endText(locale, plan.starts_at)!,
        end: endText(locale, plan.ends_at)!,
      }),
    );
  },
);

test.each([
  ["/", true],
  ["/rooms", true],
  ["/daily", true],
  ["/daily/rankings", true],
  ["/rules", true],
  ["/me", true],
  ["/results", true],
  ["/queue", true],
  ["/friends", true],
  ["/practice", false],
  ["/tutorial", false],
  ["/learn", false],
  ["/settings", false],
  ["/privacy", false],
  ["/consent", false],
  ["/login", false],
])("%s shows the banner: %s", async (path, shown) => {
  await show(path);
  await waitFor(() => expect(document.querySelector("main")).not.toBeNull());
  expect(screen.queryByRole("region", { name: "Notices" }) !== null).toBe(
    shown,
  );
});

test("a game in progress hides the banner until it ends", async () => {
  const { services } = await show("/queue");
  await screen.findByRole("region", { name: "Notices" });
  let release!: () => void;
  act(() => {
    release = services.play.hold();
  });
  expect(screen.queryByRole("region", { name: "Notices" })).toBeNull();
  act(() => release());
  expect(screen.getByRole("region", { name: "Notices" })).toBeTruthy();
});

test("a notice leaves at its end, maintenance under way is said, and nothing left leaves no banner", async () => {
  const { service, t } = await show("/");
  await screen.findByText(incident.title);
  act(() => service.at(incident.ends_at));
  expect(screen.queryByText(incident.title)).toBeNull();
  act(() => service.at(plan.starts_at));
  expect(screen.getByRole("region", { name: "Notices" }).textContent).toContain(
    t("service.maintenanceActive", { end: endText("en", plan.ends_at)! }),
  );
  act(() => service.at(plan.ends_at));
  expect(screen.queryByRole("region", { name: "Notices" })).toBeNull();
});

test("the body opens from the keyboard, and a new language asks again in it", async () => {
  const { services, service } = await show("/");
  const summary = (await screen.findByText(incident.title)).closest("summary")!;
  summary.focus();
  expect(document.activeElement).toBe(summary);
  fireEvent.click(summary);
  expect(summary.closest("details")!.open).toBe(true);
  fireEvent.change(screen.getAllByRole("combobox", { name: "Language" })[0]!, {
    target: { value: "ko" },
  });
  await waitFor(() => expect(service.locale).toHaveBeenCalledWith("ko"));
  expect(services.service).toBe(service);
});

test("an answer that lands between the first draw and the subscription still shows", async () => {
  window.history.replaceState(null, "", "/en/");
  const service = serviceStatusFake();
  const subscribe = service.subscribe;
  let early = true;
  // The start read resolves before the page listens: nobody is told, so the page must look.
  service.subscribe = (listener) => {
    if (early) {
      early = false;
      service.answer(serviceAnswer({ notices: [incident] }));
    }
    return subscribe(listener);
  };
  const services: AppServices = {
    ...dailyTestPorts(),
    service,
    i18n: await createI18n("en"),
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning: createLearning(),
    practiceCore: async () => {
      throw Error("unavailable");
    },
    trainingCore: async () => {
      throw Error("unavailable");
    },
    boardRenderer: async () => {
      throw Error("unavailable");
    },
  };
  services.learning.mark("skipped");
  render(<App services={services} />);
  expect(
    await screen.findByRole("region", {
      name: services.i18n.t("en", "service.title"),
    }),
  ).toBeTruthy();
  expect(screen.getByText(incident.title)).toBeTruthy();
});
