import { useEffect, useId, useRef, useState } from "preact/hooks";
import {
  blockOf,
  isServiceRefusal,
  nextChange,
  type ServiceBlock,
  type ServiceEntry,
} from "../services/service-status";
import { useUi } from "./context";

/**
 * The latest service-status answer and the server's clock. It renders again when an answer
 * arrives and at the next notice end or window start or end, without asking the server.
 */
export function useServiceStatus() {
  const { services } = useUi();
  const service = services.service;
  const [, setTick] = useState(0);
  const state = service.read();
  const drawn = useRef(state);
  drawn.current = state;
  useEffect(() => {
    const unsubscribe = service.subscribe(() => setTick((value) => value + 1));
    // An answer that arrived after the draw but before this subscription told nobody.
    if (service.read() !== drawn.current) setTick((value) => value + 1);
    return unsubscribe;
  }, [service]);
  const now = service.now();
  const wait = nextChange(state, now);
  const due = wait === null ? null : now + wait;
  useEffect(() => {
    if (due === null) return;
    // Timers longer than about 24 days overflow; an hour is plenty between checks.
    const delay = Math.min(due - service.now(), 3600) * 1000 + 50;
    const timer = setTimeout(() => setTick((value) => value + 1), delay);
    return () => clearTimeout(timer);
  }, [service, state, due]);
  return { state, now };
}

/** What closes `entry` now, with the id its reason is shown under. */
export function useServiceBlock(entry: ServiceEntry): {
  block: ServiceBlock | null;
  id: string | undefined;
} {
  const { state, now } = useServiceStatus();
  const id = useId();
  const block = blockOf(state, now, entry);
  return { block, id: block ? `service-block-${id}` : undefined };
}

/** A refusal from the game server means the state changed: ask for it at once. */
export function useRefusalRefresh(code: unknown) {
  const { services } = useUi();
  useEffect(() => {
    if (isServiceRefusal(code)) void services.service.refresh();
  }, [services, code]);
}
