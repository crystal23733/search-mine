import type { ServiceStatusResponse } from "@liar/protocol";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  blockOf,
  createServiceStatus,
  decodeServiceStatus,
  maintenanceAt,
  nextChange,
  noticesAt,
  type ServiceStatusState,
} from "./service-status";

const NOW = 1_800_000_000;
const FEATURES = {
  quick_match: true,
  friend_rooms: true,
  multiplayer_rooms: true,
  bot_backfill: true,
  daily_official: true,
  player_reports: true,
  ads: true,
};
function status(
  overrides: Partial<ServiceStatusResponse> = {},
): ServiceStatusResponse {
  return {
    v: 1,
    server_time: NOW,
    notices: [
      {
        id: "11111111-1111-4111-8111-111111111111",
        kind: "incident",
        locale: "ko",
        title: "방이 느립니다",
        body: "확인 중입니다.",
        starts_at: NOW - 60,
        ends_at: NOW + 600,
      },
    ],
    maintenance: null,
    features: FEATURES,
    ...overrides,
  };
}
const json = (body: unknown, init: ResponseInit = {}) =>
  new Response(JSON.stringify(body), {
    status: 200,
    headers: { "content-type": "application/json" },
    ...init,
  });
const ready = (value: ServiceStatusResponse, skew = 0): ServiceStatusState => ({
  phase: "ready",
  value,
  skew,
});

describe("service-status answers", () => {
  it("reads only the published shape", () => {
    expect(decodeServiceStatus(status())).toEqual(status());
    expect(
      decodeServiceStatus(
        status({
          maintenance: { starts_at: NOW, ends_at: NOW + 600, active: true },
        }),
      ).maintenance?.active,
    ).toBe(true);
    for (const broken of [
      { ...status(), operator: "first" },
      status({ features: { ...FEATURES, extra: true } as never }),
      status({
        notices: [{ ...status().notices[0]!, kind: "promo" as never }],
      }),
      status({ notices: [{ ...status().notices[0]!, locale: "it" }] }),
      status({ notices: Array(4).fill(status().notices[0]) }),
      { ...status(), v: 2 },
    ])
      expect(() => decodeServiceStatus(broken)).toThrow();
  });
});

describe("what the screens take from the state", () => {
  it("keeps a notice only until its end, by the server's clock", () => {
    // The screens pass the server's clock (`now()`), never the device's.
    const state = ready(status(), 30);
    expect(noticesAt(state, NOW + 599)).toHaveLength(1);
    expect(noticesAt(state, NOW + 600)).toHaveLength(0);
    expect(nextChange(state, NOW)).toBe(600);
  });

  it("turns a scheduled window into maintenance at its start and opens at its end", () => {
    const plan = { starts_at: NOW + 120, ends_at: NOW + 720, active: false };
    const state = ready(status({ notices: [], maintenance: plan }));
    expect(maintenanceAt(state, NOW)).toEqual({ ...plan, active: false });
    expect(blockOf(state, NOW, "quick_match")).toBeNull();
    expect(nextChange(state, NOW)).toBe(120);
    expect(maintenanceAt(state, NOW + 120)?.active).toBe(true);
    for (const entry of [
      "quick_match",
      "friend_rooms",
      "multiplayer_rooms",
      "daily_official",
    ] as const)
      expect(blockOf(state, NOW + 120, entry)).toEqual({
        reason: "maintenance",
        ends_at: NOW + 720,
      });
    expect(nextChange(state, NOW + 120)).toBe(600);
    expect(maintenanceAt(state, NOW + 720)).toBeNull();
    expect(blockOf(state, NOW + 720, "quick_match")).toBeNull();
  });

  it("blocks only the entry whose switch is off", () => {
    const state = ready(
      status({ features: { ...FEATURES, friend_rooms: false } }),
    );
    expect(blockOf(state, NOW, "friend_rooms")).toEqual({
      reason: "feature_disabled",
      key: "friend_rooms",
    });
    expect(blockOf(state, NOW, "quick_match")).toBeNull();
  });

  it("blocks nothing before the first answer, and keeps the last answer after a failure", () => {
    const unknown: ServiceStatusState = {
      phase: "unknown",
      value: null,
      skew: 0,
    };
    expect(blockOf(unknown, NOW, "quick_match")).toBeNull();
    expect(noticesAt(unknown, NOW)).toEqual([]);
    const failed: ServiceStatusState = {
      phase: "failed",
      value: status({ features: { ...FEATURES, quick_match: false } }),
      skew: 0,
    };
    expect(blockOf(failed, NOW, "quick_match")?.reason).toBe(
      "feature_disabled",
    );
    expect(noticesAt(failed, NOW)).toHaveLength(1);
  });
});

describe("reading service-status", () => {
  let clock = NOW * 1000;
  beforeEach(() => {
    vi.useFakeTimers();
    clock = NOW * 1000;
  });
  afterEach(() => {
    vi.useRealTimers();
  });
  function port(answer: () => Promise<Response>) {
    const fetcher = vi.fn<typeof fetch>(() => answer());
    const service = createServiceStatus({
      fetch: fetcher as unknown as typeof fetch,
      window,
      clock: () => clock,
      locale: "ko",
    });
    return { service, fetcher };
  }

  it("asks in the screen language without cookies, and allows ads only on a confirmed yes", async () => {
    const { service, fetcher } = port(async () => json(status()));
    expect(service.read().phase).toBe("unknown");
    expect(service.adsAllowed()).toBe(false);
    await service.refresh();
    const [url, init] = fetcher.mock.calls[0]!;
    expect(url).toBe("/api/v1/service-status?locale=ko");
    expect(init).toMatchObject({
      credentials: "omit",
      redirect: "error",
      cache: "no-cache",
    });
    expect(service.read()).toMatchObject({ phase: "ready", skew: 0 });
    expect(service.adsAllowed()).toBe(true);
    service.dispose();
  });

  it("refuses ads when the switch is off or the answer cannot be read, but keeps the last answer", async () => {
    let next: () => Promise<Response> = async () =>
      json(status({ features: { ...FEATURES, ads: false } }));
    const { service } = port(() => next());
    await service.refresh();
    expect(service.adsAllowed()).toBe(false);
    next = async () => json(status());
    await service.refresh();
    expect(service.adsAllowed()).toBe(true);
    const listener = vi.fn();
    service.subscribe(listener);
    for (const broken of [
      async () => json({}, { status: 503 }),
      async () => json({ ...status(), extra: 1 }),
      async () => new Response("<html>", { status: 200 }),
      async () => {
        throw TypeError("offline");
      },
    ]) {
      next = broken;
      await service.refresh();
      expect(service.read().phase).toBe("failed");
      expect(service.read().value?.notices).toHaveLength(1);
      expect(service.adsAllowed()).toBe(false);
    }
    expect(listener).toHaveBeenCalled();
    service.dispose();
  });

  it("estimates the server clock from the answer", async () => {
    clock = (NOW - 45) * 1000;
    const { service } = port(async () => json(status()));
    await service.refresh();
    expect(service.read().skew).toBe(45);
    expect(service.now()).toBe(NOW);
    service.dispose();
  });

  it("sends one request at a time, again every minute while shown and online, and on a new language", async () => {
    let release!: (value: Response) => void;
    const { service, fetcher } = port(
      () => new Promise<Response>((done) => (release = done)),
    );
    void service.refresh();
    void service.refresh();
    expect(fetcher).toHaveBeenCalledTimes(1);
    release(json(status()));
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(fetcher).toHaveBeenCalledTimes(2);
    release(json(status()));
    await vi.advanceTimersByTimeAsync(0);

    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      value: "hidden",
    });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(fetcher).toHaveBeenCalledTimes(2);
    Object.defineProperty(document, "visibilityState", {
      configurable: true,
      value: "visible",
    });
    document.dispatchEvent(new Event("visibilitychange"));
    expect(fetcher).toHaveBeenCalledTimes(3);
    release(json(status()));
    await vi.advanceTimersByTimeAsync(0);

    window.dispatchEvent(new Event("online"));
    expect(fetcher).toHaveBeenCalledTimes(4);
    release(json(status()));
    await vi.advanceTimersByTimeAsync(0);

    service.locale("ko");
    expect(fetcher).toHaveBeenCalledTimes(4);
    service.locale("ja");
    expect(fetcher.mock.calls[4]![0]).toBe("/api/v1/service-status?locale=ja");
    release(json(status()));
    await vi.advanceTimersByTimeAsync(0);

    service.dispose();
    await vi.advanceTimersByTimeAsync(120_000);
    window.dispatchEvent(new Event("online"));
    expect(fetcher).toHaveBeenCalledTimes(5);
  });
});
