import type {
  AccountDetail,
  AuditEventView,
  DashboardView,
  JobsView,
  LiveMatchesView,
  LiveRooms,
  LiveSnapshot,
  MatchDetail,
  OperatorView,
  ReportQueue,
  ReportSummary,
  ReportView,
  SanctionView,
  SessionView,
} from "@liar/admin-protocol";
import { vi } from "vitest";
import type { AdminApi } from "../src/services/api";
import type { Clock } from "../src/services/clock";
import type { Visibility } from "../src/services/visibility";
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
      "read_operations",
      "read_players",
      "read_own_audit",
      "read_all_audit",
      "read_operators",
      "manage_operators",
      "issue_sanctions",
      "issue_permanent_sanctions",
      "manage_notices",
      "manage_service",
      "void_matches",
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

export const PLAYER = "7f3a2c91-5d0e-4b8a-9c11-3e6f0a7d2b44";
export const MATCH = "9c2e71a0-1b2c-4d3e-8f40-5a6b7c4b7d93";
export const ROOM = "3d4e5f60-7182-4c93-8da4-b5c6d7e8f9a0";
export const DAILY = `2026-12-22:v1:${"b".repeat(64)}`;
export const SANCTION = "5a7c7e00-0000-4000-8000-000000000005";

export function liveSnapshot(change: Partial<LiveSnapshot> = {}): LiveSnapshot {
  return {
    observed_at: NOW - 2,
    ready: true,
    admission: "open",
    duel_matches: 38,
    bot_matches: 4,
    race_matches: 9,
    preparing_races: 1,
    connections: 214,
    connection_limit: 512,
    queued: 6,
    invite_rooms: 2,
    waiting_rooms: 11,
    playing_rooms: 9,
    ready_boards: 184,
    board_limit: 200,
    ...change,
  };
}
export function dashboardView(
  change: Partial<DashboardView> = {},
): DashboardView {
  return {
    now: NOW,
    recovery: "active",
    activity: { completed_matches: 1284, stopped_matches: 17, new_accounts: 0 },
    weekly: [
      {
        week: "2026-12-14",
        computed_at: NOW - 60,
        complete: false,
        participants: 412,
        repeat_accounts: 120,
        human_participations: 900,
        bot_participations: 138,
      },
      {
        week: "2026-12-07",
        computed_at: NOW - 86_400,
        complete: true,
        participants: 398,
        repeat_accounts: 101,
        human_participations: 850,
        bot_participations: 120,
      },
    ],
    returning: {
      cohort: "2026-12-13",
      computed_at: NOW - 60,
      complete: true,
      sample_size: 86,
      retained: 27,
    },
    live: {
      state: "available",
      observed_at: NOW - 2,
      snapshot: liveSnapshot(),
    },
    service: {
      active_window: null,
      next_window: null,
      showing_notices: 0,
      scheduled_notices: 0,
      disabled_switches: [],
    },
    reports: reportSummary(),
    ...change,
  };
}
export function reportSummary(
  change: Partial<ReportSummary> = {},
): ReportSummary {
  return {
    open: 3,
    received_day: 1,
    overdue: 1,
    by_reason: [
      { reason: "offensive_nickname", open: 1 },
      { reason: "offensive_room_name", open: 1 },
      { reason: "abusive_play", open: 1 },
      { reason: "cheating_suspected", open: 0 },
    ],
    resolved_month: 12,
    resolution_p90: 13 * 3600 + 15 * 60,
    ...change,
  };
}
export function jobsView(): JobsView {
  const run = (
    job: JobsView["jobs"][number]["job"],
    outcome: "succeeded" | "failed",
    code: string,
    ago: number,
  ) => ({
    job,
    step: `${job}_step`,
    outcome,
    result_code: code,
    started_at: NOW - ago - 5,
    finished_at: NOW - ago,
  });
  const backup = run("backup", "succeeded", "ok", 3_600);
  const failed = run("metrics", "failed", "pg_timeout", 600);
  return {
    now: NOW,
    jobs: [
      {
        job: "backup",
        last_succeeded: backup,
        last_failed: null,
        recent: [backup],
      },
      { job: "ledger", last_succeeded: null, last_failed: null, recent: [] },
      { job: "retention", last_succeeded: null, last_failed: null, recent: [] },
      {
        job: "metrics",
        last_succeeded: null,
        last_failed: failed,
        recent: [failed],
      },
    ],
  };
}
export function liveMatches(
  change: Partial<LiveMatchesView> = {},
): LiveMatchesView {
  return {
    matches: [
      {
        match_id: MATCH,
        kind: "race",
        elapsed_seconds: 192,
        safe_cells: 381,
        participants: [
          {
            account_id: PLAYER,
            nickname: "밤하늘지뢰",
            opened_safe: 186,
            connection: "connected",
          },
          {
            account_id: OTHER,
            nickname: null,
            opened_safe: 143,
            connection: "reconnecting",
          },
          {
            account_id: null,
            nickname: null,
            opened_safe: 90,
            connection: "left",
          },
        ],
      },
    ],
    next: null,
    ...change,
  };
}
export function liveRooms(change: Partial<LiveRooms> = {}): LiveRooms {
  return {
    rooms: [
      {
        room_id: ROOM,
        public: false,
        title: "주말 지뢰 모임",
        capacity: 4,
        members: 3,
        phase: "playing",
        host_nickname: "밤하늘지뢰",
        closing: false,
      },
    ],
    next: null,
    ...change,
  };
}
export const REPORT = "4e900000-0000-4000-8000-000000000001";
export const TARGET = "7a000000-0000-4000-8000-00000000a1b2";
export function reportView(change: Partial<ReportView> = {}): ReportView {
  return {
    id: REPORT,
    reason: "offensive_nickname",
    context_kind: "match",
    context_id: MATCH,
    target_id: TARGET,
    target_nickname: "초보는나가라",
    reported_text: "초보는나가라",
    created_at: NOW - 41 * 3_600,
    status: "open",
    resolved_at: null,
    resolution: null,
    resolved_by: null,
    target_reports: 4,
    ...change,
  };
}
export function reportQueue(change: Partial<ReportQueue> = {}): ReportQueue {
  return {
    now: NOW,
    summary: reportSummary(),
    reports: [
      reportView(),
      reportView({
        id: "4e900000-0000-4000-8000-000000000002",
        reason: "offensive_room_name",
        context_kind: "room",
        context_id: ROOM,
        target_id: OTHER,
        target_nickname: "달팽이왕",
        reported_text: "느림보 출입금지 방",
        created_at: NOW - 26 * 3_600,
        target_reports: 2,
      }),
      reportView({
        id: "4e900000-0000-4000-8000-000000000003",
        reason: "abusive_play",
        reported_text: null,
        created_at: NOW - 3 * 3_600,
      }),
    ],
    next: null,
    ...change,
  };
}
export function accountDetail(): AccountDetail {
  return {
    account: {
      id: PLAYER,
      nickname: "밤하늘지뢰",
      created_on: "2026-09-03",
      last_seen_on: "2026-12-20",
    },
    matches: [
      {
        match_id: MATCH,
        mode: "room",
        participants: 4,
        with_bot: false,
        reason: "clear",
        ended_at: NOW - 3_600,
        outcome: "win",
        opened_safe: 186,
        rank: 1,
        tied: false,
        forfeited: false,
      },
      {
        match_id: OTHER,
        mode: "duel",
        participants: 2,
        with_bot: true,
        reason: "server_failure",
        ended_at: NOW - 7_200,
        outcome: "abort",
        opened_safe: null,
        rank: null,
        tied: false,
        forfeited: false,
      },
    ],
    daily_records: 23,
    daily_invalidated: 0,
    sanctions: [],
  };
}
export function sanctionView(change: Partial<SanctionView> = {}): SanctionView {
  return {
    id: SANCTION,
    kind: "play_suspension",
    reason: "abusive_play",
    state: "active",
    starts_at: NOW - 86_400,
    ends_at: NOW + 6 * 86_400,
    lifted_at: null,
    lift_reason: null,
    issued_by: "op_moderator1",
    lifted_by: null,
    ...change,
  };
}
export function matchDetail(): MatchDetail {
  return {
    match_id: MATCH,
    mode: "room",
    participants: 3,
    rules_hash: "a".repeat(64),
    ended_at: NOW - 3_600,
    duration_ms: 312_000,
    reason: "clear",
    players: [
      {
        seat: 0,
        kind: "account",
        account_id: PLAYER,
        nickname: "밤하늘지뢰",
        outcome: "win",
        opened_safe: 186,
        rank: 1,
        tied: false,
        forfeited: false,
      },
      {
        seat: 1,
        kind: "bot",
        account_id: null,
        nickname: null,
        outcome: "loss",
        opened_safe: 90,
        rank: 2,
        tied: true,
        forfeited: false,
      },
      {
        seat: 2,
        kind: "deleted",
        account_id: null,
        nickname: null,
        outcome: null,
        opened_safe: null,
        rank: null,
        tied: false,
        forfeited: false,
      },
    ],
  };
}

/** An owner's console by default; each test replaces only what it is about. */
export function fakeApi(change: Partial<AdminApi> = {}): AdminApi {
  const done = () => vi.fn(async () => undefined);
  return {
    entry: vi.fn(async () => ({ environment: "production" as const })),
    redeemInvitation: done(),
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
    reconciliation: vi.fn(async () => ({
      now: NOW,
      from: NOW - 7 * 86_400 + 60,
      until: NOW - 60,
      receipts: 4,
      audited: 4,
      missing: [],
    })),
    dashboard: vi.fn(async () => dashboardView()),
    jobs: vi.fn(async () => jobsView()),
    search: vi.fn(async () => ({
      accounts: [accountDetail().account],
      match_id: null,
      next: null,
    })),
    account: vi.fn(async () => accountDetail()),
    matchDetail: vi.fn(async () => matchDetail()),
    dailies: vi.fn(async () => [
      { daily_id: DAILY, day: "2026-12-22", completions: 3, timed: 2 },
    ]),
    dailyRecords: vi.fn(async () => [
      {
        completion_id: "c1",
        account_id: PLAYER,
        nickname: "밤하늘지뢰",
        mistakes: 1,
        elapsed_ms: 83_456,
        completed_at: NOW - 600,
        invalidated: false,
      },
    ]),
    command: vi.fn(async () => ({
      result: "applied" as const,
      result_ref: SANCTION,
    })),
    reports: vi.fn(async () => reportQueue()),
    // A quiet queue unless a test says otherwise, so the menu reads as it always did.
    reportSummary: vi.fn(async () =>
      reportSummary({ open: 0, overdue: 0, received_day: 0 }),
    ),
    liveRooms: vi.fn(async () => liveRooms()),
    liveMatches: vi.fn(async () => liveMatches()),
    service: vi.fn(async () => ({
      now: NOW,
      live: {
        state: "unavailable" as const,
        observed_at: null,
        snapshot: null,
      },
      notices: [],
      windows: [],
      switches: [],
    })),
    ...change,
  };
}

export type FakeNavigation = Navigation;
export function fakeNavigation(path = "/"): FakeNavigation {
  let url = new URL(path, "https://admin.example.test");
  const listeners = new Set<() => void>();
  return {
    current: () => url,
    go: (next) => {
      url = new URL(next, url);
      for (const listener of listeners) listener();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

export class FakeVisibility implements Visibility {
  private shown = true;
  private readonly listeners = new Set<() => void>();
  visible = () => this.shown;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
  set(shown: boolean) {
    this.shown = shown;
    for (const listener of [...this.listeners]) listener();
  }
}

export interface FakeServices extends Services {
  clock: ManualClock;
  navigation: FakeNavigation;
  visibility: FakeVisibility;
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
    visibility: new FakeVisibility(),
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
