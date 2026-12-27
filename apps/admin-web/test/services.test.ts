import { AUDIT_ACTIONS } from "@liar/admin-protocol";
import tokens from "@liar/design-tokens/tokens.json";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AdminFailure } from "../src/services/api";
import { systemClock } from "../src/services/clock";
import {
  known,
  storedLocale,
  storeLocale,
  translate,
} from "../src/services/i18n";
import { createNavigation } from "../src/services/navigation";
import { createPasskeys } from "../src/services/passkeys";
import { documentVisibility } from "../src/services/visibility";
import {
  dateTime,
  dayStart,
  hoursAndMinutes,
  minutesLeft,
} from "../src/services/time";
import en from "../src/locales/en.json";
import ko from "../src/locales/ko.json";
import { fakeServices, NOW, sessionView } from "./fakes";

const refused = new AdminFailure("unauthenticated");
const settle = () => new Promise((done) => setTimeout(done));

describe("session", () => {
  it("tells a first visit apart from a session that ended", async () => {
    const { session } = fakeServices({
      session: vi.fn().mockRejectedValue(refused),
    });
    expect(session.state()).toEqual({ kind: "loading" });
    await session.refresh();
    expect(session.state()).toEqual({ kind: "signed-out", ended: false });

    const used = fakeServices().session;
    await used.refresh();
    used.refused();
    expect(used.state()).toEqual({ kind: "signed-out", ended: true });
    used.refused();
    expect(used.state()).toEqual({ kind: "signed-out", ended: true });
  });

  it("checks every minute in the background and only while signed in", async () => {
    const services = fakeServices();
    services.clock.advance(120_000);
    expect(services.api.session).not.toHaveBeenCalled();
    await services.session.refresh();
    services.clock.advance(60_000);
    expect(services.api.session).toHaveBeenLastCalledWith(true);
    await services.session.signOut();
    vi.mocked(services.api.session).mockClear();
    services.clock.advance(300_000);
    services.session.check();
    expect(services.api.session).not.toHaveBeenCalled();
  });

  it("keeps the last known state while the server is unreachable", async () => {
    const answer = vi.fn(async () => sessionView());
    const services = fakeServices({ session: answer });
    await services.session.refresh();
    answer.mockRejectedValueOnce(new AdminFailure("unavailable"));
    services.session.check();
    await settle();
    expect(services.session.state()).toMatchObject({
      kind: "signed-in",
      stale: true,
    });
    services.session.check();
    await settle();
    expect(services.session.state()).toMatchObject({
      kind: "signed-in",
      stale: false,
    });

    const absent = fakeServices({
      session: vi.fn().mockRejectedValue(new AdminFailure("unavailable")),
    }).session;
    await absent.refresh();
    expect(absent.state()).toEqual({ kind: "unavailable" });
  });

  it("ignores answers that a later one or signing out has overtaken", async () => {
    const answers: ((view: ReturnType<typeof sessionView>) => void)[] = [];
    const services = fakeServices({
      session: () =>
        new Promise<ReturnType<typeof sessionView>>((done) => {
          answers.push(done);
        }),
    });
    const { session } = services;
    const first = session.refresh();
    answers[0]!(sessionView());
    await first;

    session.check();
    const newer = session.refresh();
    answers[2]!(sessionView({ reauth_until: NOW + 300 }));
    await newer;
    answers[1]!(sessionView({ reauth_until: null }));
    await settle();
    expect(session.state()).toMatchObject({
      view: { reauth_until: NOW + 300 },
    });

    session.check();
    await session.signOut();
    answers[3]!(sessionView());
    await settle();
    expect(session.state()).toEqual({ kind: "signed-out", ended: false });
  });

  it("continues the server's time, not this computer's", async () => {
    const services = fakeServices();
    await services.session.refresh();
    services.clock.advance(12_500);
    expect(services.session.now()).toBe(NOW + 12);
    services.session.dispose();
  });
});

describe("passkeys", () => {
  const publicKeyCredential = Object.assign(function () {}, {
    parseCreationOptionsFromJSON: (value: unknown) => ({ parsed: value }),
    parseRequestOptionsFromJSON: (value: unknown) => ({ parsed: value }),
  });
  const browser = (credentials: object, api: unknown = publicKeyCredential) =>
    createPasskeys({
      PublicKeyCredential: api,
      navigator: { credentials },
    } as unknown as Window & typeof globalThis);

  it("passes the server's question on and returns the answer as JSON", async () => {
    const ask = vi.fn(async () => ({ toJSON: () => "answer" }));
    const passkeys = browser({ create: ask, get: ask });
    await expect(passkeys.create({ publicKey: "register" })).resolves.toBe(
      "answer",
    );
    await expect(passkeys.get({ publicKey: "assert" })).resolves.toBe("answer");
    expect(ask.mock.calls).toEqual([
      [{ publicKey: { parsed: "register" } }],
      [{ publicKey: { parsed: "assert" } }],
    ]);
  });

  it("explains why no passkey came back", async () => {
    for (const [name, problem] of [
      ["NotAllowedError", "cancelled"],
      ["InvalidStateError", "already_registered"],
      ["NotSupportedError", "unsupported"],
    ]) {
      const passkeys = browser({
        create: async () => {
          throw new DOMException("", name);
        },
        get: async () => null,
      });
      await expect(passkeys.create({})).rejects.toMatchObject({ problem });
      await expect(passkeys.get({})).rejects.toMatchObject({
        problem: "cancelled",
      });
    }
    const old = browser({}, null);
    expect(old.supported()).toBe(false);
    await expect(old.get({})).rejects.toMatchObject({ problem: "unsupported" });
  });
});

describe("visibility", () => {
  it("follows the tab's visibility and stops listening when asked", () => {
    const visibility = documentVisibility(document);
    const seen: boolean[] = [];
    const stop = visibility.subscribe(() => seen.push(visibility.visible()));
    const state = (value: DocumentVisibilityState) => {
      Object.defineProperty(document, "visibilityState", {
        value,
        configurable: true,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    };
    state("hidden");
    state("visible");
    stop();
    state("hidden");
    expect(seen).toEqual([false, true]);
    expect(visibility.visible()).toBe(false);
    Reflect.deleteProperty(document, "visibilityState");
    expect(visibility.visible()).toBe(true);
  });
});

describe("navigation", () => {
  it("publishes moves to its listeners until they stop listening", () => {
    const navigation = createNavigation(window);
    const moved = vi.fn();
    const stop = navigation.subscribe(moved);
    navigation.go("/audit");
    expect(navigation.current().pathname).toBe("/audit");
    window.dispatchEvent(new PopStateEvent("popstate"));
    expect(moved).toHaveBeenCalledTimes(2);
    stop();
    navigation.go("/me");
    expect(moved).toHaveBeenCalledTimes(2);
  });
});

describe("words", () => {
  it("both languages have the same messages with the same values", () => {
    expect(Object.keys(en)).toEqual(Object.keys(ko));
    const values = (text: string) =>
      [...text.matchAll(/\{\{(\w+)\}\}/g)].map((m) => m[1]).sort();
    for (const key of Object.keys(ko) as (keyof typeof ko)[]) {
      expect(ko[key].trim(), key).not.toBe("");
      expect(values(en[key]), key).toEqual(values(ko[key]));
    }
  });
  it("labels every action the server records", () => {
    for (const action of AUDIT_ACTIONS)
      expect(known(`action.${action}`), action).toBe(true);
    expect(known("action.toString")).toBe(false);
  });
  it("fills in values without interpreting them", () => {
    expect(
      translate("ko", "operators.role_title", { name: "$& {{name}}" }),
    ).toBe("$& {{name}} 계정의 역할을 바꿀까요?");
    expect(translate("en", "audit.shown")).toBe("Showing ");
  });

  afterEach(() => localStorage.clear());
  it("starts in Korean, remembers a choice and survives blocked storage", () => {
    const storage = () => localStorage;
    const blocked = () => {
      throw new DOMException("", "SecurityError");
    };
    expect(storedLocale(storage)).toBe("ko");
    storeLocale(storage, "en");
    expect(storedLocale(storage)).toBe("en");
    localStorage.setItem("liar-admin.locale", "xx");
    expect(storedLocale(storage)).toBe("ko");
    storeLocale(blocked, "en");
    expect(storedLocale(blocked)).toBe("ko");
  });
});

describe("time", () => {
  it("shows full 24-hour times in both languages", () => {
    for (const locale of ["ko", "en"] as const) {
      expect(dateTime(NOW, locale, "Asia/Seoul")).toBe("2027-01-15 17:00:00");
      expect(dateTime(1_800_025_200, locale, "Asia/Seoul")).toBe(
        "2027-01-16 00:00:00",
      );
    }
  });
  it("rounds what is left up and never goes below zero", () => {
    expect(minutesLeft(NOW + 1_741, NOW)).toBe(30);
    expect(minutesLeft(NOW + 1, NOW)).toBe(1);
    expect(minutesLeft(NOW - 5, NOW)).toBe(0);
    expect(hoursAndMinutes(718)).toBe("11:58");
    expect(hoursAndMinutes(5)).toBe("0:05");
  });
  it("turns a date into the local day's limits", () => {
    const start = dayStart("2027-01-31")!;
    expect(new Date(start * 1000).getHours()).toBe(0);
    expect(new Date(dayStart("2027-01-31", 1)! * 1000).getDate()).toBe(1);
    expect(dayStart("")).toBeUndefined();
    expect(dayStart("31/01/2027")).toBeUndefined();
  });
  it("repeats until it is stopped", () => {
    vi.useFakeTimers();
    const run = vi.fn();
    const stop = systemClock.every(1_000, run);
    vi.advanceTimersByTime(2_000);
    stop();
    vi.advanceTimersByTime(2_000);
    expect(run).toHaveBeenCalledTimes(2);
    expect(systemClock.now()).toBe(Date.now());
    vi.useRealTimers();
  });
});

describe("colours", () => {
  const luminance = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((at) => {
      const value = parseInt(hex.slice(at, at + 2), 16) / 255;
      return value <= 0.04045
        ? value / 12.92
        : ((value + 0.055) / 1.055) ** 2.4;
    }) as [number, number, number];
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const contrast = (one: string, two: string) => {
    const [light, dark] = [luminance(one), luminance(two)].sort(
      (a, b) => b - a,
    ) as [number, number];
    return (light + 0.05) / (dark + 0.05);
  };
  it("keeps every text readable on every surface it is used on", () => {
    const c = tokens.operator.colors;
    const surfaces = [c.background, c.panel, c.surface, c.selected];
    const pairs = [
      ...[c.text, c.soft, c.muted, c.link].flatMap((text) =>
        surfaces.map((on) => [text, on]),
      ),
      [c.faint, c.panel],
      [c["on-accent"], c.accent],
      [c["on-danger-fill"], c["danger-fill"]],
      [c.text, c["danger-surface"]],
      [c.text, c["accent-surface"]],
      [c.muted, c["accent-surface"]],
      [c.muted, c["success-surface"]],
      [c.link, c["accent-surface"]],
      [c.success, c["success-surface"]],
      [c.success, c.surface],
      [c.danger, c["danger-surface"]],
      [c.danger, c["accent-surface"]],
      [c.danger, c.surface],
      [c.info, c["info-surface"]],
    ] as [string, string][];
    for (const [text, on] of pairs)
      expect(contrast(text, on), `${text} on ${on}`).toBeGreaterThanOrEqual(
        4.5,
      );
  });
});
