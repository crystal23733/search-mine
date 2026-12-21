import type { SessionView } from "@liar/admin-protocol";
import { AdminFailure, type AccountApi } from "./api";
import type { Clock } from "./clock";

export type SessionState =
  | { kind: "loading" }
  /** `ended` is true when a session that was in use stopped working. */
  | { kind: "signed-out"; ended: boolean }
  | { kind: "unavailable" }
  /** `stale` means the last automatic check could not reach the server. */
  | {
      kind: "signed-in";
      view: SessionView;
      receivedAt: number;
      stale: boolean;
    };

export interface SessionStore {
  state(): SessionState;
  subscribe(listener: () => void): () => void;
  /** Reads the session because the person did something. */
  refresh(): Promise<void>;
  /** Reads it in the background, which never extends the idle limit. */
  check(): void;
  signOut(): Promise<void>;
  /** The server refused this browser's session. */
  refused(): void;
  /** The server's time in seconds, continued from the last answer. */
  now(): number;
  dispose(): void;
}

const CHECK_EVERY = 60_000;

export function createSession(
  api: () => Pick<AccountApi, "session" | "signOut">,
  clock: Clock,
): SessionStore {
  let state: SessionState = { kind: "loading" };
  const listeners = new Set<() => void>();
  const set = (next: SessionState) => {
    state = next;
    for (const listener of listeners) listener();
  };

  // Answers can arrive out of order; one is used only if nothing newer has been.
  let asked = 0;
  let settled = 0;

  async function load(background: boolean) {
    const request = ++asked;
    const overtaken = () => {
      if (request < settled) return true;
      settled = request;
      return false;
    };
    try {
      const view = await api().session(background);
      if (overtaken()) return;
      set({ kind: "signed-in", view, receivedAt: clock.now(), stale: false });
    } catch (error) {
      if (overtaken()) return;
      if (error instanceof AdminFailure && error.code === "unauthenticated")
        return refused();
      if (state.kind === "signed-in") set({ ...state, stale: true });
      else set({ kind: "unavailable" });
    }
  }
  function refused() {
    settled = ++asked;
    if (state.kind !== "signed-out")
      set({ kind: "signed-out", ended: state.kind === "signed-in" });
  }
  const check = () => {
    if (state.kind === "signed-in") void load(true);
  };
  const stop = clock.every(CHECK_EVERY, check);

  return {
    state: () => state,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    refresh: () => load(false),
    check,
    signOut: async () => {
      await api().signOut();
      settled = ++asked;
      set({ kind: "signed-out", ended: false });
    },
    refused,
    now: () =>
      state.kind === "signed-in"
        ? state.view.now +
          Math.max(0, Math.floor((clock.now() - state.receivedAt) / 1000))
        : Math.floor(clock.now() / 1000),
    dispose: () => {
      stop();
      listeners.clear();
    },
  };
}
