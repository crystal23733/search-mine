import type { CommandOutcome, Permission } from "@liar/admin-protocol";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/preact";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "../src/App";
import { AdminFailure, type AdminApi } from "../src/services/api";
import { measuresFor, resolution, tailMatches } from "../src/services/reports";
import {
  fakeServices,
  liveMatches,
  liveRooms,
  MATCH,
  NOW,
  OTHER,
  REPORT,
  reportQueue,
  reportSummary,
  reportView,
  ROOM,
  SANCTION,
  sessionView,
  TARGET,
} from "./fakes";

const MODERATOR: Permission[] = [
  "read_own_access",
  "manage_own_sessions",
  "manage_own_passkeys",
  "read_operations",
  "read_players",
  "read_own_audit",
  "issue_sanctions",
];
const VIEWER = MODERATOR.filter(
  (permission) => !["read_own_audit", "issue_sanctions"].includes(permission),
);
const ROOM_REPORT = "4e900000-0000-4000-8000-000000000002";

afterEach(cleanup);
const settled = (action: () => unknown) =>
  act(async () => {
    action();
    await new Promise((done) => setTimeout(done));
  });
async function show(
  api: Partial<AdminApi>,
  path: string,
  permissions?: Permission[],
) {
  const services = fakeServices(
    {
      session: vi.fn(async () =>
        sessionView(
          permissions && {
            permissions,
            role: permissions.includes("issue_sanctions")
              ? "moderator"
              : "viewer",
          },
        ),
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
const type = (label: string | RegExp, value: string) =>
  settled(() =>
    fireEvent.input(dialog().getByLabelText(label), { target: { value } }),
  );
const submit = (name: string | RegExp) =>
  dialog().getByRole("button", { name }) as HTMLButtonElement;
const sent = (api: AdminApi) =>
  vi.mocked(api.command).mock.calls.map(([submission]) => submission);
function call(api: AdminApi, index: number) {
  const found = sent(api)[index];
  if (!found) throw new Error(`no command ${index}`);
  return found;
}
const outcome = (
  result: CommandOutcome["result"],
  result_ref: string | null = null,
) => ({ result, result_ref });

describe("report rules", () => {
  it("offers room measures only for a report made in a room", () => {
    expect(measuresFor(reportView())).toEqual([
      "account_reset_nickname",
      "account_suspend",
      "account_exclude_ranking",
      "none",
    ]);
    expect(measuresFor(reportView({ context_kind: "room" }))).toEqual([
      "account_reset_nickname",
      "account_suspend",
      "account_exclude_ranking",
      "room_reset_name",
      "room_close",
      "none",
    ]);
  });

  it("links only the sanction a measure made, and resolves nothing after a failed one", () => {
    const report = reportView();
    const actioned = (sanction_id: string | null) => ({
      kind: "report_resolve",
      report_id: REPORT,
      resolution: { outcome: "actioned", reason: "abusive_play", sanction_id },
    });
    const made = outcome("applied", SANCTION);
    expect(resolution(report, "account_suspend", "abusive_play", made)).toEqual(
      actioned(SANCTION),
    );
    expect(
      resolution(
        report,
        "account_suspend",
        "abusive_play",
        outcome("unchanged"),
      ),
    ).toEqual(actioned(null));
    // A room's ID is no sanction, and neither is nothing at all.
    expect(
      resolution(
        report,
        "room_close",
        "abusive_play",
        outcome("applied", ROOM),
      ),
    ).toEqual(actioned(null));
    expect(resolution(report, "none", "abusive_play")).toEqual(actioned(null));
    for (const result of ["not_found", "conflict"] as const)
      expect(
        resolution(report, "account_suspend", "abusive_play", outcome(result)),
      ).toBeNull();
  });

  it("compares the last six characters of a match ID as the server does", () => {
    expect(tailMatches(" 4B7D93 ", MATCH)).toBe(true);
    expect(tailMatches("4b7d9", MATCH)).toBe(false);
    expect(tailMatches("e4b7d93", MATCH)).toBe(false);
  });
});

describe("report badge", () => {
  const reports = () =>
    within(screen.getByRole("navigation")).getByRole("link", {
      name: /^신고 큐/,
    });

  it("counts open reports next to the menu and reads again every minute in the background", async () => {
    const summary = vi.fn(async () => reportSummary({ open: 3, overdue: 0 }));
    const services = await show({ reportSummary: summary }, "/dashboard");
    expect(summary).toHaveBeenCalledWith(true);
    expect(reports().textContent).toBe("신고 큐3 미처리 신고 3건");
    expect(reports().querySelector(".menu-badge--danger")).toBeNull();

    summary.mockResolvedValue(reportSummary({ open: 4, overdue: 1 }));
    await settled(() => services.clock.advance(59_000));
    expect(summary).toHaveBeenCalledTimes(1);
    await settled(() => services.clock.advance(1_000));
    expect(summary).toHaveBeenCalledTimes(2);
    expect(summary).toHaveBeenLastCalledWith(true);
    expect(reports().textContent).toBe(
      "신고 큐4 미처리 신고 4건, 40시간 넘은 신고 1건",
    );
    expect(reports().querySelector(".menu-badge--danger")).not.toBeNull();
  });

  it("shows no badge for an empty queue, a failed read or a recovery", async () => {
    const summary = vi.fn(async () => reportSummary({ open: 0, overdue: 0 }));
    const services = await show({ reportSummary: summary }, "/dashboard");
    expect(reports().textContent).toBe("신고 큐");

    summary.mockResolvedValue(reportSummary({ open: 2, overdue: 0 }));
    await settled(() => services.clock.advance(60_000));
    expect(reports().textContent).toBe("신고 큐2 미처리 신고 2건");
    summary.mockRejectedValue(new AdminFailure("quarantined"));
    await settled(() => services.clock.advance(60_000));
    expect(reports().textContent).toBe("신고 큐");
  });

  it("never asks without the right to read players", async () => {
    const summary = vi.fn(async () => reportSummary());
    await show(
      { reportSummary: summary },
      "/dashboard",
      VIEWER.filter((permission) => permission !== "read_players"),
    );
    expect(summary).not.toHaveBeenCalled();
  });
});

describe("report queue", () => {
  it("shows how long the last thirty days of decisions took, open reports left out", async () => {
    const decided = () =>
      screen.getByRole("group", { name: "처리 시간 p90 · 30일" });
    await show({}, "/reports");
    expect(decided().textContent).toBe(
      "처리 시간 p90 · 30일13시간 15분처리 12건 · 미처리 제외",
    );
    expect(decided().className).not.toContain("tile--danger");
    cleanup();

    await show(
      {
        reports: async () =>
          reportQueue({
            summary: reportSummary({ resolution_p90: 48 * 3600 + 60 }),
          }),
      },
      "/reports",
    );
    expect(decided().textContent).toContain("48시간 1분");
    expect(decided().className).toContain("tile--danger");
    cleanup();

    await show(
      {
        reports: async () =>
          reportQueue({
            summary: reportSummary({ resolved_month: 0, resolution_p90: null }),
          }),
      },
      "/reports",
    );
    expect(decided().textContent).toBe(
      "처리 시간 p90 · 30일—30일 안에 처리한 신고 없음",
    );
  });

  it("lists open reports oldest first with what was shown and how often the target was reported", async () => {
    const services = await show({}, "/reports");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(
      "신고 큐",
    );
    expect(
      screen.getByRole("navigation").textContent?.indexOf("신고 큐"),
    ).toBeGreaterThan(0);
    expect(screen.getByRole("group", { name: "미처리" }).textContent).toContain(
      "3",
    );
    expect(
      screen.getByRole("group", { name: "40시간 넘은 미처리" }).textContent,
    ).toContain("1");
    const rows = screen.getAllByRole("row").slice(1) as [
      HTMLElement,
      HTMLElement,
      HTMLElement,
    ];
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringMatching(
        /41시간.*부적절한 닉네임.*초보는나가라.*“초보는나가라”.*매치.*4b7d93.*4/,
      ),
      expect.stringMatching(
        /26시간.*부적절한 방 이름.*달팽이왕.*느림보 출입금지 방.*방/,
      ),
      expect.stringMatching(/3시간.*부적절한 플레이.*초보는나가라.*—/),
    ]);
    expect(rows[0].querySelector(".overdue")).not.toBeNull();
    expect(rows[1].querySelector(".overdue")).toBeNull();
    expect(
      within(rows[0])
        .getByRole("link", { name: "초보는나가라" })
        .getAttribute("href"),
    ).toBe(`/players/${TARGET}`);
    // The page asked for open reports and never shows who reported.
    expect(services.api.reports).toHaveBeenCalledWith({});
    await settled(() =>
      fireEvent.click(screen.getByRole("tab", { name: "처리됨" })),
    );
    expect(
      screen.getByRole("tab", { name: "처리됨" }).getAttribute("aria-selected"),
    ).toBe("true");
    expect(services.api.reports).toHaveBeenLastCalledWith({
      status: "actioned",
    });
    const reasons = within(
      screen.getByRole("group", { name: "사유로 거르기" }),
    );
    await settled(() =>
      fireEvent.click(
        reasons.getByRole("button", { name: /부적절한 방 이름/ }),
      ),
    );
    expect(services.api.reports).toHaveBeenLastCalledWith({
      status: "actioned",
      reason: "offensive_room_name",
    });
  });

  it("shows how a decided report ended and gives a viewer no buttons", async () => {
    await show(
      {
        reports: vi.fn(async () =>
          reportQueue({
            reports: [
              reportView({
                status: "actioned",
                resolved_at: NOW - 600,
                resolution: {
                  outcome: "actioned",
                  reason: "offensive_nickname",
                  sanction_id: SANCTION,
                },
                resolved_by: "첫 관리자",
              }),
              reportView({
                id: "4e900000-0000-4000-8000-000000000009",
                status: "dismissed",
                resolved_at: NOW - 60,
                resolution: { outcome: "dismissed", reason: "no_violation" },
              }),
            ],
          }),
        ),
      },
      "/reports",
      VIEWER,
    );
    const rows = screen.getAllByRole("row").slice(1) as [
      HTMLElement,
      HTMLElement,
    ];
    expect(rows[0].textContent).toMatch(/조치.*부적절한 닉네임.*첫 관리자/);
    expect(rows[1].textContent).toMatch(/기각.*위반 아님.*—/);
    expect(screen.queryByRole("button", { name: /조치|기각/ })).toBeNull();
  });

  it("dismisses a report with a reason and keeps the note in the audit log only", async () => {
    const services = await show({}, "/reports", MODERATOR);
    await press("초보는나가라 · 부적절한 닉네임 신고 기각");
    expect(dialog().getByRole("heading").textContent).toContain("초보는나가라");
    // A target without a name is still told apart by its account ID.
    expect(dialog().getByText(TARGET)).toBeTruthy();
    expect(submit("기각").disabled).toBe(true);
    // A dismissal is never told to anyone.
    expect(
      dialog().getByText("이용자에게는 보이지 않고 감사 기록에만 남습니다"),
    ).toBeTruthy();
    await choose("기각 사유", "insufficient_evidence");
    await type("운영 메모", "증거 부족");
    await settled(() => fireEvent.click(submit("기각")));
    expect(sent(services.api)).toEqual([
      expect.objectContaining({
        command: {
          kind: "report_resolve",
          report_id: REPORT,
          resolution: { outcome: "dismissed", reason: "insufficient_evidence" },
        },
        memo: "증거 부족",
        confirmation: null,
      }),
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("status").textContent).toBe("신고를 처리했습니다.");
    expect(services.api.reports).toHaveBeenCalledTimes(2);
  });

  it("sends the measure first and links the sanction it made to the report", async () => {
    const command = vi
      .fn()
      .mockResolvedValueOnce(outcome("applied", SANCTION))
      .mockResolvedValueOnce(outcome("applied", REPORT));
    const services = await show({ command }, "/reports", MODERATOR);
    await press("초보는나가라 · 부적절한 닉네임 신고 조치");
    // The report's own reason is chosen already.
    expect(
      (dialog().getByLabelText("사유 코드") as HTMLSelectElement).value,
    ).toBe("offensive_nickname");
    // A sanction's reason is shown to the player it applies to.
    expect(dialog().getByText("이용자에게 안내되는 사유입니다")).toBeTruthy();
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: "이용 정지" })),
    );
    await settled(() => fireEvent.click(submit("조치하고 처리")));
    const measure = call(services.api, 0);
    const resolve = call(services.api, 1);
    expect(measure.command).toEqual({
      kind: "account_suspend",
      account_id: TARGET,
      duration: "7d",
      reason: "offensive_nickname",
    });
    expect(resolve.command).toEqual({
      kind: "report_resolve",
      report_id: REPORT,
      resolution: {
        outcome: "actioned",
        reason: "offensive_nickname",
        sanction_id: SANCTION,
      },
    });
    expect(resolve.command_key).not.toBe(measure.command_key);
    expect(screen.getByRole("status").textContent).toBe("신고를 처리했습니다.");
  });

  it("leaves the report open when its measure could not be applied", async () => {
    const command = vi.fn().mockResolvedValueOnce(outcome("not_found"));
    const services = await show({ command }, "/reports", MODERATOR);
    await press("초보는나가라 · 부적절한 닉네임 신고 조치");
    await settled(() => fireEvent.click(submit("조치하고 처리")));
    expect(sent(services.api)).toHaveLength(1);
    expect(call(services.api, 0).command.kind).toBe("account_reset_nickname");
    expect(screen.getByRole("status").textContent).toBe(
      "조치를 적용하지 못해 신고는 그대로 두었습니다. 대상을 찾지 못했습니다. 화면을 새로 읽었습니다.",
    );
  });

  it("can act on a room report with a room measure, or close a report without a new measure", async () => {
    const command = vi.fn(async () => outcome("applied", ROOM));
    const services = await show({ command }, "/reports", MODERATOR);
    await press("달팽이왕 · 부적절한 방 이름 신고 조치");
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: "방 이름 초기화" })),
    );
    await settled(() => fireEvent.click(submit("조치하고 처리")));
    expect(sent(services.api).map((item) => item.command)).toEqual([
      { kind: "room_reset_name", room_id: ROOM, reason: "offensive_room_name" },
      {
        kind: "report_resolve",
        report_id: ROOM_REPORT,
        resolution: {
          outcome: "actioned",
          reason: "offensive_room_name",
          sanction_id: null,
        },
      },
    ]);
    command.mockClear();
    await press("초보는나가라 · 부적절한 닉네임 신고 조치");
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: "조치 없이 처리" })),
    );
    await settled(() => fireEvent.click(submit("처리")));
    expect(sent(services.api).map((item) => item.command)).toEqual([
      {
        kind: "report_resolve",
        report_id: REPORT,
        resolution: {
          outcome: "actioned",
          reason: "offensive_nickname",
          sanction_id: null,
        },
      },
    ]);
  });

  it("asks the owner to retype the target and check a passkey before a measure without an end", async () => {
    const services = await show({}, "/reports");
    await press("초보는나가라 · 부적절한 닉네임 신고 조치");
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: "이용 정지" })),
    );
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: /영구/ })),
    );
    const confirm = submit("조치하고 처리");
    expect(confirm.disabled).toBe(true);
    await type("확인을 위해 초보는나가라를 입력하세요", "초보는나가라");
    expect(confirm.disabled).toBe(false);
    await settled(() => fireEvent.click(confirm));
    expect(call(services.api, 0)).toEqual(
      expect.objectContaining({ confirmation: "초보는나가라" }),
    );
    expect(call(services.api, 1).confirmation).toBeNull();
  });
});

describe("live actions", () => {
  it("gives a moderator room measures and the owner the void, with a closing room marked", async () => {
    const rooms = liveRooms({
      rooms: [
        liveRooms().rooms[0]!,
        {
          room_id: OTHER,
          public: true,
          title: "느림보 출입금지 방",
          capacity: 4,
          members: 2,
          phase: "waiting",
          host_nickname: "달팽이왕",
          closing: false,
        },
        {
          room_id: "3d4e5f60-7182-4c93-8da4-b5c6d7e8f9a1",
          public: true,
          title: "곧 닫힘",
          capacity: 2,
          members: 2,
          phase: "results",
          host_nickname: "쿼카",
          closing: true,
        },
      ],
    });
    await show({ liveRooms: vi.fn(async () => rooms) }, "/live", MODERATOR);
    expect(screen.queryByRole("button", { name: /무효 종료/ })).toBeNull();
    expect(
      screen.getByRole("button", { name: "주말 지뢰 모임 라운드 후 닫기" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "느림보 출입금지 방 방 닫기" }),
    ).toBeTruthy();
    const closing = screen.getByRole("row", { name: /곧 닫힘/ });
    expect(closing.textContent).toContain("닫히는 중");
    expect(within(closing).queryByRole("button", { name: /닫기/ })).toBeNull();
    cleanup();
    await show({}, "/live", VIEWER);
    expect(
      screen.queryByRole("button", { name: /닫기|초기화|무효/ }),
    ).toBeNull();
  });

  it("closes or renames a room with a reason after naming it in the dialog", async () => {
    const services = await show({}, "/live", MODERATOR);
    await press("주말 지뢰 모임 이름 초기화");
    expect(dialog().getByText("밤하늘지뢰")).toBeTruthy();
    await choose("사유 코드", "offensive_room_name");
    await settled(() => fireEvent.click(submit("이름 초기화")));
    expect(call(services.api, 0).command).toEqual({
      kind: "room_reset_name",
      room_id: ROOM,
      reason: "offensive_room_name",
    });
    expect(screen.getByRole("status").textContent).toBe(
      "적용했습니다. 화면을 새로 읽었습니다.",
    );
    await press("주말 지뢰 모임 라운드 후 닫기");
    expect(dialog().getByText(/라운드가 끝나고 1분 뒤/)).toBeTruthy();
    await choose("사유 코드", "abusive_play");
    await settled(() => fireEvent.click(submit("라운드 후 닫기")));
    expect(call(services.api, 1).command).toEqual({
      kind: "room_close",
      room_id: ROOM,
      reason: "abusive_play",
    });
  });

  it("voids a match only after a reason, the retyped last six characters and a fresh passkey", async () => {
    const command = vi.fn(async () => outcome("applied", MATCH));
    const services = await show({ command }, "/live");
    await press(/4b7d93 무효 종료/);
    const facts = dialog().getByRole("list", { name: "참가자 전원" });
    expect(facts.textContent).toMatch(/밤하늘지뢰.*닉네임 없음.*봇/);
    expect(
      dialog().getByText(
        "모든 참가자의 승패와 순위가 기록되지 않으며 되돌릴 수 없습니다.",
      ),
    ).toBeTruthy();
    expect(
      dialog().getByText("이용자에게는 보이지 않고 감사 기록에만 남습니다"),
    ).toBeTruthy();
    const confirm = submit("무효 종료");
    await choose("사유 코드", "stuck_match");
    const field = /매치 ID 끝 6자리 4b7d93/;
    await type(field, "4b7d9");
    expect(confirm.disabled).toBe(true);
    await type(field, "4B7D93");
    expect(confirm.disabled).toBe(false);
    await settled(() => fireEvent.click(confirm));
    expect(sent(services.api)).toEqual([
      expect.objectContaining({
        command: { kind: "match_void", match_id: MATCH, reason: "stuck_match" },
        confirmation: "4B7D93",
      }),
    ]);
    expect(screen.getByRole("status").textContent).toBe("무효 종료했습니다.");
  });

  it("says when the match ended while the owner was typing", async () => {
    await show(
      { command: vi.fn(async () => outcome("conflict", MATCH)) },
      "/live",
    );
    await press(/4b7d93 무효 종료/);
    await choose("사유 코드", "abusive_play");
    await type(/매치 ID 끝 6자리/, "4b7d93");
    await settled(() => fireEvent.click(submit("무효 종료")));
    expect(screen.getByRole("status").textContent).toBe(
      "이미 종료된 매치입니다. 저장된 결과는 바뀌지 않았습니다.",
    );
    expect(liveMatches().matches[0]?.match_id).toBe(MATCH);
  });
});
