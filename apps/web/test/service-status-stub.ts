import type { ServiceStatusResponse } from "@liar/protocol";
import type {
  ServiceStatusPort,
  ServiceStatusState,
} from "../src/services/service-status";

export const SERVICE_NOW = 1_800_000_000;
export const ALL_ON = {
  quick_match: true,
  friend_rooms: true,
  multiplayer_rooms: true,
  bot_backfill: true,
  daily_official: true,
  player_reports: true,
  ads: true,
};
export function serviceAnswer(
  overrides: Partial<ServiceStatusResponse> = {},
): ServiceStatusResponse {
  return {
    v: 1,
    server_time: SERVICE_NOW,
    notices: [],
    maintenance: null,
    features: ALL_ON,
    ...overrides,
  };
}

/**
 * A service-status port whose answer and clock the test sets. It imports no test runner so
 * browser harnesses can use it without the dev server re-bundling.
 */
export function serviceStatusStub(
  state: ServiceStatusState = { phase: "unknown", value: null, skew: 0 },
) {
  const listeners = new Set<() => void>();
  let current = state;
  let now = SERVICE_NOW;
  const port: ServiceStatusPort & {
    set(next: ServiceStatusState): void;
    answer(value: ServiceStatusResponse): void;
    at(seconds: number): void;
  } = {
    read: () => current,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    refresh: async () => {},
    locale: () => {},
    adsAllowed: () =>
      current.phase === "ready" && current.value?.features.ads === true,
    now: () => now,
    dispose: () => listeners.clear(),
    set(next) {
      current = next;
      for (const listener of [...listeners]) listener();
    },
    answer(value) {
      port.set({ phase: "ready", value, skew: 0 });
    },
    at(seconds) {
      now = seconds;
      for (const listener of [...listeners]) listener();
    },
  };
  return port;
}
