import { vi } from "vitest";
import type { ServiceStatusState } from "../src/services/service-status";
import { serviceStatusStub } from "./service-status-stub";
export { ALL_ON, SERVICE_NOW, serviceAnswer } from "./service-status-stub";

/** The stub with recorded reads, for unit tests. */
export function serviceStatusFake(state?: ServiceStatusState) {
  const port = serviceStatusStub(state);
  return Object.assign(port, {
    refresh: vi.fn(port.refresh),
    locale: vi.fn(port.locale),
  });
}
