import type { AdminErrorCode } from "@liar/admin-protocol";
import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { AdminFailure } from "../services/api";

export type Resource<T> =
  | { kind: "loading"; value?: T }
  | { kind: "ready"; value: T }
  | { kind: "failed"; value?: T; code: AdminErrorCode };

export function failureCode(error: unknown): AdminErrorCode {
  return error instanceof AdminFailure ? error.code : "unavailable";
}

/** Loads on mount and on request; only the newest answer is shown. */
export function useResource<T>(
  load: () => Promise<T>,
): [Resource<T>, () => Promise<void>] {
  const [resource, setResource] = useState<Resource<T>>({ kind: "loading" });
  const latest = useRef(0);
  const loader = useRef(load);
  loader.current = load;
  const reload = useCallback(async () => {
    const request = ++latest.current;
    setResource(({ value }) => ({ kind: "loading", value }));
    try {
      const value = await loader.current();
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
