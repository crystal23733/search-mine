import type {
  NoticeView,
  Permission,
  ServiceView,
  SwitchView,
  WindowView,
} from "@liar/admin-protocol";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/preact";
import { describe, expect, it, vi } from "vitest";
import { App } from "../src/App";
import { AdminFailure, type AdminApi } from "../src/services/api";
import { emptyDraft, localInput, noticeTexts } from "../src/services/notices";
import {
  fakeServices,
  liveSnapshot,
  NOW,
  sessionView,
  type FakeServices,
} from "./fakes";

const UUID =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const VIEWER: Permission[] = [
  "read_own_access",
  "manage_own_sessions",
  "manage_own_passkeys",
  "read_operations",
  "read_players",
];
const MODERATOR: Permission[] = [
  ...VIEWER,
  "read_own_audit",
  "issue_sanctions",
  "manage_notices",
];
const OWNER: Permission[] = [
  ...MODERATOR,
  "read_all_audit",
  "read_operators",
  "manage_operators",
  "issue_permanent_sanctions",
  "manage_service",
];

function notice(change: Partial<NoticeView> = {}): NoticeView {
  return {
    id: "a1000000-0000-4000-8000-000000000001",
    kind: "info",
    state: "showing",
    starts_at: NOW - 600,
    ends_at: NOW + 3_600,
    withdrawn_at: null,
    reason: "service_announcement",
    created_by: "op_moderator1",
    withdrawn_by: null,
    texts: [
      { locale: "en", title: "Rooms reopen", body: "Back at 10." },
      { locale: "ko", title: "방 다시 열림", body: "10시에 엽니다." },
    ],
    ...change,
  };
}
function window(change: Partial<WindowView> = {}): WindowView {
  return {
    id: "b1000000-0000-4000-8000-000000000001",
    state: "scheduled",
    starts_at: NOW + 3_600,
    ends_at: NOW + 5_400,
    ended_early: false,
    reason: "planned_maintenance",
    close_reason: null,
    created_by: "첫 관리자",
    closed_by: null,
    ...change,
  };
}
const KEYS = [
  "quick_match",
  "friend_rooms",
  "multiplayer_rooms",
  "bot_backfill",
  "daily_official",
  "player_reports",
  "ads",
] as const;
function switches(change: Partial<SwitchView> = {}): SwitchView[] {
  return KEYS.map((key) => ({
    key,
    enabled: true,
    revision: 0,
    reason: null,
    updated_at: null,
    updated_by: null,
    ...(key === change.key ? change : {}),
  }));
}
function serviceView(change: Partial<ServiceView> = {}): ServiceView {
  return {
    now: NOW,
    live: {
      state: "available",
      observed_at: NOW - 2,
      snapshot: liveSnapshot({ admission: "scheduled" }),
    },
    notices: [
      notice({
        id: "a1000000-0000-4000-8000-000000000002",
        kind: "incident",
        state: "scheduled",
        starts_at: NOW + 600,
        texts: [{ locale: "en", title: "Slow rooms", body: "Checking." }],
      }),
      notice(),
      notice({
        id: "a1000000-0000-4000-8000-000000000003",
        kind: "maintenance",
        state: "showing",
        starts_at: NOW - 60,
        texts: [{ locale: "en", title: "Maintenance", body: "At 10." }],
      }),
      notice({
        id: "a1000000-0000-4000-8000-000000000004",
        state: "withdrawn",
        withdrawn_at: NOW - 30,
        withdrawn_by: "첫 관리자",
      }),
    ],
    windows: [
      window(),
      window({
        id: "b1000000-0000-4000-8000-000000000002",
        state: "active",
        starts_at: NOW - 60,
        ends_at: NOW + 1_800,
      }),
      window({
        id: "b1000000-0000-4000-8000-000000000003",
        state: "cancelled",
        close_reason: "issued_in_error",
        closed_by: "첫 관리자",
      }),
    ],
    switches: switches({
      key: "ads",
      enabled: false,
      revision: 3,
      reason: "abuse_mitigation",
      updated_at: NOW - 120,
      updated_by: "첫 관리자",
    }),
    ...change,
  };
}

const settled = (action: () => unknown) =>
  act(async () => {
    action();
    await new Promise((done) => setTimeout(done));
  });
async function show(
  path: string,
  permissions: Permission[],
  api: Partial<AdminApi> = {},
  checked: number | null = NOW + 300,
): Promise<FakeServices> {
  let reauth_until = checked;
  const services = fakeServices(
    {
      service: vi.fn(async () => serviceView()),
      reauthenticate: vi.fn(async () => {
        reauth_until = NOW + 300;
      }),
      session: vi.fn(async () =>
        sessionView({
          reauth_until,
          permissions,
          role: permissions.includes("manage_service")
            ? "owner"
            : permissions.includes("manage_notices")
              ? "moderator"
              : "viewer",
        }),
      ),
      ...api,
    },
    path,
  );
  render(
    <App services={services} initialLocale="ko" onLocale={() => undefined} />,
  );
  await act(() => services.session.refresh());
  await settled(() => undefined);
  return services;
}
const dialog = () => within(screen.getByRole("dialog"));
const press = (name: string | RegExp) =>
  settled(() => fireEvent.click(screen.getByRole("button", { name })));
const choose = (label: string, value: string) =>
  settled(() =>
    fireEvent.change(dialog().getByLabelText(label), { target: { value } }),
  );
const type = (label: string, value: string) =>
  settled(() =>
    fireEvent.input(dialog().getByLabelText(label), { target: { value } }),
  );
const pick = (name: string | RegExp) =>
  settled(() => fireEvent.click(dialog().getByRole("radio", { name })));
const submit = (name: string | RegExp) =>
  dialog().getByRole("button", { name }) as HTMLButtonElement;
const table = (name: string) =>
  within(screen.getByRole("group", { name })).getAllByRole("row").slice(1);
const sent = (services: FakeServices, call = 0) =>
  vi.mocked(services.api.command).mock.calls[call]![0];

describe("notice texts as the game server checks them", () => {
  it("keeps the languages written, needs English and counts what players see", () => {
    const draft = emptyDraft();
    expect(noticeTexts(draft)).toBeUndefined();
    draft.ko = { title: "안내", body: "본문" };
    // Korean alone is not enough.
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "  Notice ", body: "Line one\nLine two" };
    expect(noticeTexts(draft)).toEqual([
      { locale: "en", title: "Notice", body: "Line one\nLine two" },
      { locale: "ko", title: "안내", body: "본문" },
    ]);
    draft.ja = { title: "お知らせ", body: "" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.ja = { title: "", body: "" };
    draft.en = { title: "가".repeat(40), body: "ok" };
    expect(noticeTexts(draft)).toHaveLength(2);
    // Seven characters a player counts, but more bytes than the game keeps for a title.
    draft.en = { title: "👨‍👩‍👧‍👦".repeat(7), body: "ok" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "a".repeat(41), body: "ok" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "Two\nlines", body: "ok" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "ok", body: "1\n2\n3\n4\n5\n6" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "o\u200bk", body: "ok" };
    expect(noticeTexts(draft)).toBeUndefined();
    draft.en = { title: "ok", body: "b".repeat(281) };
    expect(noticeTexts(draft)).toBeUndefined();
  });

  it("turns a local date and time into seconds and back", () => {
    const value = localInput(NOW);
    expect(value).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/);
    expect(new Date(value).getTime() / 1000).toBe(NOW - (NOW % 60));
  });
});

describe("notices", () => {
  it("lists notices for a viewer without any button", async () => {
    await show("/notices", VIEWER);
    expect(screen.getByRole("link", { name: "공지" })).toBeTruthy();
    expect(screen.getByRole("link", { name: "점검" })).toBeTruthy();
    expect(screen.getByRole("link", { name: "기능 스위치" })).toBeTruthy();
    const rows = table("공지 목록");
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringMatching(/예정.*장애.*Slow rooms.*1개 언어.*op_moderator1/),
      expect.stringMatching(/게시 중.*안내.*Rooms reopen.*2개 언어/),
      expect.stringMatching(/게시 중.*점검.*Maintenance/),
      expect.stringMatching(/철회됨.*안내.*첫 관리자/),
    ]);
    expect(screen.queryByRole("button", { name: /새 공지/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /철회/ })).toBeNull();
  });

  it("lets a moderator publish in two languages now, and resend after an edit as the same notice", async () => {
    const command = vi
      .fn()
      .mockRejectedValueOnce(new AdminFailure("live_unavailable"))
      .mockResolvedValue({ result: "applied", result_ref: null });
    const services = await show("/notices", MODERATOR, { command }, null);
    await press("새 공지");
    expect(dialog().queryByText("패스키 재인증 필요")).toBeNull();
    const publish = () => submit("공지 게시");
    expect(publish().disabled).toBe(true);
    await pick("장애");
    await type("끝나는 시각", localInput(NOW + 7_200));
    await type("제목", "Rooms are slow");
    expect(dialog().getByText("14/40자")).toBeTruthy();
    await type("본문", "We are on it.");
    await pick(/한국어/);
    await type("제목", "방이 느립니다");
    await type("본문", "확인 중입니다.");
    await choose("사유 코드", "incident_response");
    expect(publish().disabled).toBe(false);
    await settled(() => fireEvent.click(publish()));
    expect(dialog().getByRole("alert").textContent).toContain(
      "적용됐는지 알 수 없습니다",
    );
    const first = sent(services);
    expect(first.command).toEqual({
      kind: "notice_publish",
      notice_id: expect.stringMatching(UUID),
      notice_kind: "incident",
      starts_at: null,
      ends_at: NOW + 7_200 - ((NOW + 7_200) % 60),
      texts: [
        { locale: "en", title: "Rooms are slow", body: "We are on it." },
        { locale: "ko", title: "방이 느립니다", body: "확인 중입니다." },
      ],
      reason: "incident_response",
    });
    await type("본문", "확인 중입니다. 곧 알려 드립니다.");
    await settled(() => fireEvent.click(publish()));
    const second = sent(services, 1);
    expect(second.command_key).not.toBe(first.command_key);
    expect(second.command).toMatchObject({
      notice_id: (first.command as { notice_id: string }).notice_id,
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(
      screen.getByText("적용했습니다. 화면을 새로 읽었습니다."),
    ).toBeTruthy();
    expect(services.api.service).toHaveBeenCalledTimes(2);
  });

  it("withdraws only notices still to come or showing, and leaves maintenance notices to their window", async () => {
    const services = await show("/notices", MODERATOR);
    const buttons = screen.getAllByRole("button", { name: /철회/ });
    expect(buttons).toHaveLength(2);
    await settled(() => fireEvent.click(buttons[1]!));
    expect(
      dialog().getByRole("heading", { name: /Rooms reopen/ }),
    ).toBeTruthy();
    await choose("사유 코드", "issued_in_error");
    await settled(() => fireEvent.click(submit("공지 철회")));
    expect(sent(services).command).toEqual({
      kind: "notice_withdraw",
      notice_id: "a1000000-0000-4000-8000-000000000001",
      reason: "issued_in_error",
    });
  });
});

describe("maintenance", () => {
  it("shows admission and matches under way, and leaves changes to the owner", async () => {
    const services = await show("/maintenance", MODERATOR);
    const status = within(screen.getByRole("region", { name: "현재 상태" }));
    expect(status.getByText("점검 예정 · 아직 열림")).toBeTruthy();
    expect(status.getByText("51")).toBeTruthy();
    expect(table("점검 창").map((row) => row.textContent)).toEqual([
      expect.stringMatching(/예정.*계획 점검.*첫 관리자/),
      expect.stringMatching(/진행 중/),
      expect.stringMatching(/취소됨.*첫 관리자/),
    ]);
    expect(screen.queryByRole("button", { name: /점검 예약/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /취소|지금 종료/ })).toBeNull();
    await settled(() => services.clock.advance(10_000));
    expect(vi.mocked(services.api.service).mock.calls.at(-1)).toEqual([true]);
  });

  it("schedules a window with a fresh passkey and the notice players will read", async () => {
    const services = await show("/maintenance", OWNER, {}, null);
    await press("점검 예약");
    expect(dialog().getByText("패스키 재인증 필요")).toBeTruthy();
    await pick("지금 시작");
    await type("끝나는 시각", localInput(NOW + 3_600));
    await type("제목", "Maintenance");
    await type("본문", "Back within the hour.");
    await choose("사유 코드", "planned_maintenance");
    const schedule = () => submit("점검 예약");
    expect(schedule().disabled).toBe(true);
    await settled(() =>
      fireEvent.click(
        dialog().getByRole("button", { name: "패스키로 재인증" }),
      ),
    );
    expect(schedule().disabled).toBe(false);
    await settled(() => fireEvent.click(schedule()));
    expect(sent(services).command).toEqual({
      kind: "maintenance_schedule",
      window_id: expect.stringMatching(UUID),
      starts_at: NOW,
      ends_at: NOW + 3_600,
      texts: [
        { locale: "en", title: "Maintenance", body: "Back within the hour." },
      ],
      reason: "planned_maintenance",
    });
  });

  it("keeps a window shorter than five minutes from being sent", async () => {
    await show("/maintenance", OWNER);
    await press("점검 예약");
    await pick("지금 시작");
    await type("끝나는 시각", localInput(NOW + 240));
    await type("제목", "Maintenance");
    await type("본문", "Short.");
    await choose("사유 코드", "planned_maintenance");
    expect(submit("점검 예약").disabled).toBe(true);
    expect(dialog().getByText(/5분에서 24시간/)).toBeTruthy();
  });

  it("cancels a window ahead and ends one under way", async () => {
    const services = await show("/maintenance", OWNER);
    await press(/취소/);
    await choose("사유 코드", "issued_in_error");
    await settled(() => fireEvent.click(submit("점검 취소")));
    expect(sent(services).command).toEqual({
      kind: "maintenance_cancel",
      window_id: "b1000000-0000-4000-8000-000000000001",
      reason: "issued_in_error",
    });
    await press(/지금 종료/);
    await choose("사유 코드", "planned_maintenance");
    await settled(() => fireEvent.click(submit("지금 종료")));
    expect(sent(services, 1).command).toEqual({
      kind: "maintenance_end_now",
      window_id: "b1000000-0000-4000-8000-000000000002",
      reason: "planned_maintenance",
    });
  });
});

describe("feature switches", () => {
  it("shows each switch with what turning it off does and who changed it last", async () => {
    await show("/switches", MODERATOR);
    const rows = table("기능 스위치 목록");
    expect(rows).toHaveLength(7);
    expect(rows[0]!.textContent).toMatch(/빠른 대전.*켜짐.*바뀐 적 없음/);
    expect(rows[6]!.textContent).toMatch(
      /광고.*광고를 요청하지 않습니다.*꺼짐.*첫 관리자.*악용 대응/,
    );
    expect(screen.queryByRole("button", { name: /끄기|켜기/ })).toBeNull();
  });

  it("changes a switch with the revision read, and reads again when another change came first", async () => {
    const services = await show(
      "/switches",
      OWNER,
      {
        command: vi.fn(async () => ({
          result: "conflict" as const,
          result_ref: null,
        })),
      },
      null,
    );
    await press("봇 채우기 끄기");
    expect(dialog().getByText("패스키 재인증 필요")).toBeTruthy();
    await choose("사유 코드", "incident_response");
    await settled(() =>
      fireEvent.click(
        dialog().getByRole("button", { name: "패스키로 재인증" }),
      ),
    );
    await settled(() => fireEvent.click(submit("끄기")));
    expect(sent(services).command).toEqual({
      kind: "switch_set",
      key: "bot_backfill",
      enabled: false,
      revision: 0,
      reason: "incident_response",
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(
      screen.getByText(/다른 변경이 먼저 반영됐습니다/).textContent,
    ).toContain("다시 읽었습니다");
    expect(services.api.service).toHaveBeenCalledTimes(2);
    cleanup();
    const again = await show("/switches", OWNER);
    await press("광고 켜기");
    await choose("사유 코드", "issued_in_error");
    await settled(() => fireEvent.click(submit("켜기")));
    expect(sent(again).command).toEqual({
      kind: "switch_set",
      key: "ads",
      enabled: true,
      revision: 3,
      reason: "issued_in_error",
    });
    expect(
      screen.getByText("적용했습니다. 화면을 새로 읽었습니다."),
    ).toBeTruthy();
  });
});
