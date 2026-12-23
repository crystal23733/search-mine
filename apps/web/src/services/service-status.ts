import type {
  MaintenancePlan,
  ServiceFeatures,
  ServiceNotice,
  ServiceStatusResponse,
} from "@liar/protocol";
import { readJsonResponse } from "./json-response";
import { LOCALES, type Locale } from "./locale";
import {
  bool,
  int,
  list,
  one,
  optional,
  struct,
  text,
  uuid,
  type Decode,
} from "./wire-decode";

const MAX_BYTES = 16 * 1024;
const TIMEOUT_MS = 2500;
const EVERY_MS = 60_000;

/** The entries a player starts, each closed by maintenance or by its own switch. */
export type ServiceEntry =
  "quick_match" | "friend_rooms" | "multiplayer_rooms" | "daily_official";
export type ServiceBlock =
  | { reason: "maintenance"; ends_at: number }
  | { reason: "feature_disabled"; key: ServiceEntry };
/** Refusal codes the game server sends when maintenance or a switch closed an entry. */
export const SERVICE_REFUSALS = [
  "maintenance",
  "feature_disabled",
  "daily_maintenance",
  "daily_feature_disabled",
] as const;
export type ServiceRefusal = (typeof SERVICE_REFUSALS)[number];
export const isServiceRefusal = (code: unknown): code is ServiceRefusal =>
  SERVICE_REFUSALS.includes(code as ServiceRefusal);
/** The message for a refusal code from the game server, or null for any other code. */
export function refusalKey(code: unknown) {
  return code === "maintenance" || code === "daily_maintenance"
    ? ("service.refusedMaintenance" as const)
    : code === "feature_disabled" || code === "daily_feature_disabled"
      ? ("service.refusedFeature" as const)
      : null;
}

export interface ServiceStatusState {
  /** `failed` keeps the last answer: the screens still use it, ads do not. */
  phase: "unknown" | "ready" | "failed";
  value: ServiceStatusResponse | null;
  /** Server seconds minus device seconds when the last answer arrived. */
  skew: number;
}
export interface ServiceStatusPort {
  read(): ServiceStatusState;
  subscribe(listener: () => void): () => void;
  refresh(): Promise<void>;
  /** Asks again when the screen language changes. */
  locale(locale: Locale): void;
  /** Only a readable answer from the last attempt that says ads are on. */
  adsAllowed(): boolean;
  /** The server's clock in seconds, as far as the last answer tells. */
  now(): number;
  dispose(): void;
}

const notice: Decode<ServiceNotice> = struct({
  id: uuid,
  kind: one("info", "incident", "maintenance"),
  locale: one(...LOCALES),
  title: text(/^[\s\S]{1,160}$/),
  body: text(/^[\s\S]{1,1120}$/),
  starts_at: int(),
  ends_at: int(),
});
const plan: Decode<MaintenancePlan> = struct({
  starts_at: int(),
  ends_at: int(),
  active: bool,
});
const features: Decode<ServiceFeatures> = struct({
  quick_match: bool,
  friend_rooms: bool,
  multiplayer_rooms: bool,
  bot_backfill: bool,
  daily_official: bool,
  player_reports: bool,
  ads: bool,
});
export const decodeServiceStatus: Decode<ServiceStatusResponse> = struct({
  v: one(1),
  server_time: int(),
  notices: list(notice, 3),
  maintenance: optional(plan),
  features,
});

/** Notices still showing at `now`, in the order the server gave. */
export function noticesAt(
  state: ServiceStatusState,
  now: number,
): ServiceNotice[] {
  return (state.value?.notices ?? []).filter(
    (item) => item.starts_at <= now && now < item.ends_at,
  );
}

/** The window players should hear about at `now`, if it has not ended. */
export function maintenanceAt(
  state: ServiceStatusState,
  now: number,
): MaintenancePlan | null {
  const window = state.value?.maintenance;
  if (!window || now >= window.ends_at) return null;
  return { ...window, active: now >= window.starts_at };
}

/** Why `entry` cannot start at `now`; null when nothing known closes it. */
export function blockOf(
  state: ServiceStatusState,
  now: number,
  entry: ServiceEntry,
): ServiceBlock | null {
  const window = maintenanceAt(state, now);
  if (window?.active) return { reason: "maintenance", ends_at: window.ends_at };
  if (state.value && !state.value.features[entry])
    return { reason: "feature_disabled", key: entry };
  return null;
}

/** Seconds until a notice ends or a window starts or ends; null when nothing is due. */
export function nextChange(
  state: ServiceStatusState,
  now: number,
): number | null {
  const window = state.value?.maintenance;
  const moments = [
    ...(state.value?.notices ?? []).flatMap((item) => [
      item.starts_at,
      item.ends_at,
    ]),
    ...(window ? [window.starts_at, window.ends_at] : []),
  ].filter((moment) => moment > now);
  return moments.length ? Math.min(...moments) - now : null;
}

export interface ServiceStatusDependencies {
  fetch: typeof fetch;
  window: Window;
  /** Device clock in milliseconds. */
  clock(): number;
  locale: Locale;
}

export function createServiceStatus(
  deps: ServiceStatusDependencies,
): ServiceStatusPort {
  let state: ServiceStatusState = { phase: "unknown", value: null, skew: 0 };
  let language = deps.locale;
  let pending: Promise<void> | undefined;
  let disposed = false;
  const listeners = new Set<() => void>();
  const seconds = () => Math.floor(deps.clock() / 1000);
  const publish = (next: ServiceStatusState) => {
    state = next;
    for (const listener of [...listeners]) listener();
  };
  async function ask(): Promise<void> {
    const signal = AbortSignal.timeout(TIMEOUT_MS);
    try {
      const response = await deps.fetch(
        `/api/v1/service-status?locale=${encodeURIComponent(language)}`,
        {
          method: "GET",
          credentials: "omit",
          redirect: "error",
          // The page's own copy may be 15 seconds old right after a refusal; the public
          // nginx cache still answers most of these.
          cache: "no-cache",
          signal,
        },
      );
      if (response.status !== 200) throw Error("unavailable");
      const value = decodeServiceStatus(
        await readJsonResponse(response, signal, MAX_BYTES),
      );
      if (!disposed)
        publish({ phase: "ready", value, skew: value.server_time - seconds() });
    } catch {
      if (!disposed) publish({ ...state, phase: "failed" });
    }
  }
  const refresh = () => {
    if (disposed) return Promise.resolve();
    pending ??= ask().finally(() => {
      pending = undefined;
    });
    return pending;
  };
  const shown = () =>
    deps.window.document.visibilityState !== "hidden" &&
    deps.window.navigator.onLine;
  const wake = () => {
    if (shown()) void refresh();
  };
  const timer = setInterval(wake, EVERY_MS);
  deps.window.addEventListener("online", wake);
  deps.window.document.addEventListener("visibilitychange", wake);
  return {
    read: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    refresh,
    locale(next) {
      if (next === language) return;
      language = next;
      // An answer already on its way is in the old language: ask again after it.
      if (pending) void pending.then(refresh);
      else void refresh();
    },
    adsAllowed: () =>
      state.phase === "ready" && state.value?.features.ads === true,
    now: () => seconds() + state.skew,
    dispose() {
      disposed = true;
      clearInterval(timer);
      deps.window.removeEventListener("online", wake);
      deps.window.document.removeEventListener("visibilitychange", wake);
      listeners.clear();
    },
  };
}
