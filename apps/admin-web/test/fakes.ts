import type {
  AuditEventView,
  OperatorView,
  SessionView,
} from "@liar/admin-protocol";
import { vi } from "vitest";
import type { AdminApi } from "../src/services/api";
import type { Clock } from "../src/services/clock";
import type { Navigation } from "../src/services/navigation";
import type { Passkeys } from "../src/services/passkeys";
import { createSession } from "../src/services/session";
import type { Services } from "../src/ui/context";

export const NOW = 1_800_000_000;

export class ManualClock implements Clock {
  private time = 0;
  private readonly timers = new Set<{
    every: number;
    next: number;
    run: () => void;
  }>();
  now = () => this.time;
  every = (every: number, run: () => void) => {
    const timer = { every, next: this.time + every, run };
    this.timers.add(timer);
    return () => this.timers.delete(timer);
  };
  advance(milliseconds: number) {
    const end = this.time + milliseconds;
    for (;;) {
      const due = [...this.timers]
        .filter((timer) => timer.next <= end)
        .sort((a, b) => a.next - b.next)[0];
      if (!due) break;
      this.time = due.next;
      due.next += due.every;
      due.run();
    }
    this.time = end;
  }
}

export const OWNER = "00000000-0000-4000-8000-000000000001";
export const OTHER = "00000000-0000-4000-8000-000000000002";

export function sessionView(change: Partial<SessionView> = {}): SessionView {
  return {
    environment: "production",
    operator_id: OWNER,
    session_id: "10000000-0000-4000-8000-000000000001",
    display_name: "첫 관리자",
    role: "owner",
    permissions: [
      "read_own_access",
      "manage_own_sessions",
      "manage_own_passkeys",
      "read_own_audit",
      "read_all_audit",
      "read_operators",
      "manage_operators",
    ],
    now: NOW,
    idle_expires_at: NOW + 1_800,
    absolute_expires_at: NOW + 43_200,
    reauth_until: NOW + 300,
    ...change,
  };
}
export function operatorView(change: Partial<OperatorView> = {}): OperatorView {
  return {
    id: OTHER,
    display_name: "야간 담당",
    role: "moderator",
    status: "active",
    created_at: NOW - 86_400,
    disabled_at: null,
    revision: 3,
    ...change,
  };
}
export function auditEvent(
  change: Partial<AuditEventView> = {},
): AuditEventView {
  return {
    id: crypto.randomUUID(),
    occurred_at: NOW,
    operator_id: OWNER,
    operator_name: "첫 관리자",
    action: "login.succeeded",
    target_kind: null,
    target_ref: null,
    outcome: "succeeded",
    reason_code: null,
    detail: {},
    ...change,
  };
}

/** An owner's console by default; each test replaces only what it is about. */
export function fakeApi(change: Partial<AdminApi> = {}): AdminApi {
  const done = () => vi.fn(async () => undefined);
  return {
    entry: vi.fn(async () => ({ environment: "production" as const })),
    startSignIn: vi.fn(async () => ({
      authorization_url: "https://provider.example.test/",
    })),
    redeemInvitation: vi.fn(async () => ({
      authorization_url: "https://provider.example.test/invited",
    })),
    assertionOptions: vi.fn(async () => "assertion-question"),
    signIn: done(),
    enrollmentOptions: vi.fn(async () => "registration-question"),
    enroll: done(),
    session: vi.fn(async () => sessionView()),
    signOut: done(),
    reauthOptions: vi.fn(async () => "reauth-question"),
    reauthenticate: done(),
    passkeys: vi.fn(async () => [
      { id: "p1", label: "노트북", created_at: NOW, last_used_at: null },
      { id: "p2", label: "보안 키", created_at: NOW, last_used_at: NOW },
    ]),
    passkeyOptions: vi.fn(async () => "passkey-question"),
    addPasskey: done(),
    removePasskey: done(),
    sessions: vi.fn(async () => [
      {
        id: "s1",
        current: true,
        created_at: NOW,
        last_seen_at: NOW,
        absolute_expires_at: NOW,
      },
      {
        id: "s2",
        current: false,
        created_at: NOW,
        last_seen_at: NOW,
        absolute_expires_at: NOW,
      },
    ]),
    revokeSession: done(),
    operators: vi.fn(async () => [
      operatorView({ id: OWNER, display_name: "첫 관리자", role: "owner" }),
      operatorView(),
    ]),
    invite: vi.fn(async (role) => ({
      code: "ABCDE-FGHJK-LMNPQ-RSTUV",
      role,
      expires_at: NOW + 86_400,
    })),
    changeRole: done(),
    disable: done(),
    audit: vi.fn(async () => ({ events: [auditEvent()], next_before: null })),
    ...change,
  };
}

export interface FakeNavigation extends Navigation {
  left: string[];
}
export function fakeNavigation(path = "/"): FakeNavigation {
  let url = new URL(path, "https://admin.example.test");
  const listeners = new Set<() => void>();
  const left: string[] = [];
  return {
    left,
    current: () => url,
    go: (next) => {
      url = new URL(next, url);
      for (const listener of listeners) listener();
    },
    leave: (next) => void left.push(next),
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export interface FakeServices extends Services {
  clock: ManualClock;
  navigation: FakeNavigation;
}
export function fakeServices(
  api: Partial<AdminApi> = {},
  path = "/",
  passkeys: Partial<Passkeys> = {},
): FakeServices {
  const clock = new ManualClock();
  const complete = fakeApi(api);
  return {
    api: complete,
    clock,
    navigation: fakeNavigation(path),
    session: createSession(() => complete, clock),
    passkeys: {
      supported: () => true,
      create: vi.fn(async (options) => `created:${options}`),
      get: vi.fn(async (options) => `answered:${options}`),
      ...passkeys,
    },
    copy: vi.fn(async () => undefined),
  };
}
