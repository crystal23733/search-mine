import type { AdminErrorCode } from "@liar/admin-protocol";
import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { AdminFailure } from "../services/api";
import { useAdmin } from "./context";

export type Resource<T> =
  | { kind: "loading"; value?: T }
  | { kind: "ready"; value: T }
  | { kind: "failed"; value?: T; code: AdminErrorCode };

export function failureCode(error: unknown): AdminErrorCode {
  return error instanceof AdminFailure ? error.code : "unavailable";
}

/**
 * Loads on mount and on request; only the newest answer is shown. A background reload keeps
 * the shown value while it waits, and keeps it after a failure as well.
 */
export function useResource<T>(
  load: (background: boolean) => Promise<T>,
): [Resource<T>, (background?: boolean) => Promise<void>] {
  const [resource, setResource] = useState<Resource<T>>({ kind: "loading" });
  const latest = useRef(0);
  const loader = useRef(load);
  loader.current = load;
  const reload = useCallback(async (background = false) => {
    const request = ++latest.current;
    if (!background) setResource(({ value }) => ({ kind: "loading", value }));
    try {
      const value = await loader.current(background);
      if (request === latest.current) setResource({ kind: "ready", value });
    } catch (error) {
      if (request === latest.current)
        setResource(({ value }) => ({
          kind: "failed",
          value,
          code: failureCode(error),
        }));
    }
  }, []);
  useEffect(() => {
    void reload();
    return () => {
      latest.current += 1;
    };
  }, [reload]);
  return [resource, reload];
}

/**
 * Live screens read again on their own, as background requests that never extend the idle
 * limit. A hidden tab waits, and reads once as soon as it is shown again.
 */
export const REFRESH_EVERY = 10_000;
export function useRefresh(reload: (background: boolean) => Promise<void>) {
  const { services } = useAdmin();
  useEffect(() => {
    const { clock, visibility } = services;
    const read = () => {
      if (visibility.visible()) void reload(true);
    };
    const stopTimer = clock.every(REFRESH_EVERY, read);
    const stopWatching = visibility.subscribe(read);
    return () => {
      stopTimer();
      stopWatching();
    };
  }, [services, reload]);
}
