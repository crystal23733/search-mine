import type { AccountDetail, Permission } from "@liar/admin-protocol";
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
import { CommandKeys, confirms, memoLength } from "../src/services/sanctions";
import {
  accountDetail,
  fakeServices,
  NOW,
  PLAYER,
  SANCTION,
  sanctionView,
  sessionView,
} from "./fakes";

const UUID =
  /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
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

const settled = (action: () => unknown) =>
  act(async () => {
    action();
    await new Promise((done) => setTimeout(done));
  });
async function show(
  api: Partial<AdminApi>,
  path = `/players/${PLAYER}`,
  permissions?: Permission[],
  checked: number | null = NOW + 300,
) {
  // A passkey check moves the session's limit forward, as the server does.
  let reauth_until = checked;
  const services = fakeServices(
    {
      reauthenticate: vi.fn(async () => {
        reauth_until = NOW + 300;
      }),
      session: vi.fn(async () =>
        sessionView({
          reauth_until,
          ...(permissions && {
            permissions,
            role: permissions.includes("issue_sanctions")
              ? "moderator"
              : "viewer",
          }),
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
const submit = (name: string | RegExp) =>
  dialog().getByRole("button", { name }) as HTMLButtonElement;
function detail(change: Partial<AccountDetail> = {}): AccountDetail {
  return { ...accountDetail(), ...change };
}

describe("command rules shared with the operator service", () => {
  it("retyping compares names as the server does", () => {
    const named = detail().account;
    expect(confirms(" 밤하늘지뢰 ", named)).toBe(true);
    expect(confirms("밤하늘", named)).toBe(false);
    const unnamed = { ...named, nickname: null };
    expect(confirms("7D2B44", unnamed)).toBe(true);
    expect(confirms("밤하늘지뢰", unnamed)).toBe(false);
    expect(memoLength("  👨‍👩‍👧‍👦 가 ")).toBe(3);
  });

  it("keeps one key while the same command is sent again", () => {
    let made = 0;
    const keys = new CommandKeys(() => `key-${++made}`);
    expect(keys.key("a")).toBe("key-1");
    expect(keys.key("a")).toBe("key-1");
    expect(keys.key("b")).toBe("key-2");
    expect(keys.key("a")).toBe("key-3");
  });
});

describe("player measures", () => {
  it("shows a year of measures, who issued them and the daily records taken out", async () => {
    await show({
      account: vi.fn(async () =>
        detail({
          daily_records: 23,
          daily_invalidated: 2,
          sanctions: [
            sanctionView(),
            sanctionView({
              id: "s2",
              kind: "ranking_exclusion",
              reason: "cheating_suspected",
              state: "ended",
              starts_at: NOW - 50 * 86_400,
              ends_at: NOW - 43 * 86_400,
            }),
            sanctionView({
              id: "s3",
              kind: "nickname_reset",
              reason: "offensive_nickname",
              state: "applied",
              ends_at: NOW - 86_400,
              issued_by: null,
            }),
            sanctionView({
              id: "s4",
              state: "lifted",
              ends_at: null,
              lifted_at: NOW - 3_600,
              lift_reason: "appeal_accepted",
              lifted_by: "crystal",
            }),
          ],
        }),
      ),
    });
    expect(screen.getByText("이용 정지 중")).toBeTruthy();
    const history = within(screen.getByRole("group", { name: "제재 이력" }));
    const rows = history.getAllByRole("row").slice(1);
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringMatching(
        /이용 정지.*부적절한 플레이.*활성.*op_moderator1.*해제/,
      ),
      expect.stringMatching(/순위 제외.*부정행위 의심.*만료/),
      expect.stringMatching(/닉네임 초기화.*부적절한 닉네임.*적용 완료.*—/),
      expect.stringMatching(
        /이용 정지.*종료 없음.*해제됨.*이의 제기 인정.*crystal/,
      ),
    ]);
    const daily = within(screen.getByRole("region", { name: "공식 데일리" }));
    expect(daily.getByText("23")).toBeTruthy();
    expect(daily.getByText("2")).toBeTruthy();
  });

  it("offers measures by permission: none for a viewer, nothing endless for a moderator", async () => {
    await show({}, undefined, VIEWER);
    expect(screen.queryByRole("button", { name: "이용 정지" })).toBeNull();
    expect(screen.getByText("활성 제재 없음")).toBeTruthy();
    expect(screen.getByText("제재 이력이 없습니다.")).toBeTruthy();
    await settled(() => undefined);
  });

  it("lets a moderator suspend for a week with a code and a private note, without a passkey", async () => {
    const services = await show({}, undefined, MODERATOR, null);
    expect(screen.queryByRole("button", { name: /영구 정지/ })).toBeNull();
    await press("이용 정지");
    expect(dialog().queryByText("패스키 재인증 필요")).toBeNull();
    expect(
      (dialog().getByRole("radio", { name: /영구/ }) as HTMLInputElement)
        .disabled,
    ).toBe(true);
    const apply = () => submit("7일 이용 정지 적용");
    expect(apply().disabled).toBe(true);
    await choose("사유 코드", "abusive_play");
    await type("운영 메모", "  신고 R-2291 확인  ");
    expect(dialog().getByText(/12\/200/)).toBeTruthy();
    expect(apply().disabled).toBe(false);
    await type("운영 메모", "가".repeat(201));
    expect(apply().disabled).toBe(true);
    await type("운영 메모", "신고 R-2291 확인");
    await settled(() => fireEvent.click(apply()));
    const sent = vi.mocked(services.api.command).mock.calls[0]![0];
    expect(sent.command_key).toMatch(UUID);
    expect(sent).toEqual({
      command_key: sent.command_key,
      command: {
        kind: "account_suspend",
        account_id: PLAYER,
        duration: "7d",
        reason: "abusive_play",
      },
      memo: "신고 R-2291 확인",
      confirmation: null,
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("status").textContent).toContain("적용했습니다");
    expect(services.api.account).toHaveBeenCalledTimes(2);
  });

  it("resends a refused command with its key, and a changed one with a new key", async () => {
    const command = vi
      .fn<AdminApi["command"]>()
      .mockRejectedValueOnce(new AdminFailure("live_unavailable"))
      .mockRejectedValueOnce(new AdminFailure("live_unavailable"))
      .mockResolvedValue({ result: "unchanged", result_ref: null });
    const services = await show({ command }, undefined, MODERATOR);
    await press("순위 제외");
    await settled(() =>
      fireEvent.click(dialog().getByRole("radio", { name: "30일" })),
    );
    await choose("사유 코드", "cheating_suspected");
    await settled(() => fireEvent.click(submit("30일 순위 제외 적용")));
    expect(dialog().getByRole("alert").textContent).toContain("게임 서버");
    await settled(() => fireEvent.click(submit("30일 순위 제외 적용")));
    await choose("사유 코드", "abusive_play");
    await settled(() => fireEvent.click(submit("30일 순위 제외 적용")));
    const keys = command.mock.calls.map(([sent]) => sent.command_key);
    expect(keys[1]).toBe(keys[0]);
    expect(keys[2]).not.toBe(keys[0]);
    expect(command.mock.calls[2]![0].command).toMatchObject({
      kind: "account_exclude_ranking",
      duration: "30d",
    });
    expect(screen.getByRole("status").textContent).toContain(
      "이미 그 상태입니다",
    );
    expect(services.api.account).toHaveBeenCalledTimes(2);
  });

  it("resets a nickname with no period", async () => {
    const services = await show({}, undefined, MODERATOR);
    await press("닉네임 초기화");
    expect(dialog().queryByRole("radio", { name: "7일" })).toBeNull();
    await choose("사유 코드", "offensive_nickname");
    await settled(() => fireEvent.click(submit("닉네임 초기화 적용")));
    expect(vi.mocked(services.api.command).mock.calls[0]![0].command).toEqual({
      kind: "account_reset_nickname",
      account_id: PLAYER,
      reason: "offensive_nickname",
    });
  });

  it("asks the owner for a fresh passkey and the retyped name before an endless measure", async () => {
    const services = await show({}, undefined, undefined, null);
    await press(/영구 정지/);
    expect(
      dialog().getByRole("heading", {
        name: /밤하늘지뢰 계정에 영구 이용 정지/,
      }),
    ).toBeTruthy();
    expect(dialog().getByText("패스키 재인증 필요")).toBeTruthy();
    await choose("사유 코드", "cheating_suspected");
    await type("확인을 위해 밤하늘지뢰를 입력하세요", "밤하늘");
    const apply = () => submit("영구 이용 정지 적용");
    expect(apply().disabled).toBe(true);
    await settled(() =>
      fireEvent.click(
        dialog().getByRole("button", { name: "패스키로 재인증" }),
      ),
    );
    expect(apply().disabled).toBe(true);
    await type("확인을 위해 밤하늘지뢰를 입력하세요", " 밤하늘지뢰 ");
    expect(apply().disabled).toBe(false);
    await settled(() => fireEvent.click(apply()));
    expect(vi.mocked(services.api.command).mock.calls[0]![0]).toMatchObject({
      command: { kind: "account_suspend", duration: "permanent" },
      confirmation: " 밤하늘지뢰 ",
    });
  });

  it("asks for the last six characters of an account without a name", async () => {
    const services = await show({
      account: vi.fn(async () =>
        detail({
          account: { ...accountDetail().account, nickname: null },
        }),
      ),
      command: vi.fn(async () => {
        throw new AdminFailure("confirmation_mismatch");
      }),
    });
    await press(/영구 정지/);
    await choose("사유 코드", "abusive_play");
    await type("확인을 위해 7d2b44를 입력하세요", "7d2b44");
    await settled(() => fireEvent.click(submit("영구 이용 정지 적용")));
    expect(dialog().getByRole("alert").textContent).toContain(
      "다시 입력한 값이 대상과 다릅니다",
    );
    expect(services.api.command).toHaveBeenCalledTimes(1);
  });

  it("lifts a measure, and only the owner with a fresh passkey lifts an endless one", async () => {
    const sanctions = [
      sanctionView(),
      sanctionView({ id: "endless", kind: "ranking_exclusion", ends_at: null }),
    ];
    const account = vi.fn(async () => detail({ sanctions }));
    let services = await show({ account }, undefined, MODERATOR);
    const history = () =>
      within(screen.getByRole("group", { name: "제재 이력" }));
    expect(history().getAllByRole("button", { name: /해제/ })).toHaveLength(1);
    await settled(() =>
      fireEvent.click(history().getByRole("button", { name: /해제/ })),
    );
    expect(dialog().queryByText("패스키 재인증 필요")).toBeNull();
    await choose("해제 사유", "early_release");
    await settled(() => fireEvent.click(submit("해제")));
    expect(vi.mocked(services.api.command).mock.calls[0]![0].command).toEqual({
      kind: "sanction_lift",
      sanction_id: SANCTION,
      reason: "early_release",
    });
    cleanup();
    services = await show({ account }, undefined, undefined, null);
    const buttons = history().getAllByRole("button", { name: /해제/ });
    expect(buttons).toHaveLength(2);
    await settled(() => fireEvent.click(buttons[1]!));
    expect(dialog().getByText("패스키 재인증 필요")).toBeTruthy();
  });

  it("says when the target is gone and reads the page again", async () => {
    const services = await show(
      {
        command: vi.fn(async () => ({
          result: "not_found" as const,
          result_ref: null,
        })),
      },
      undefined,
      MODERATOR,
    );
    await press("이용 정지");
    await choose("사유 코드", "abusive_play");
    await settled(() => fireEvent.click(submit("7일 이용 정지 적용")));
    expect(screen.getByRole("status").textContent).toContain(
      "대상을 찾지 못했습니다",
    );
    expect(services.api.account).toHaveBeenCalledTimes(2);
  });
});

describe("daily records", () => {
  it("takes a record out of the rankings and puts it back", async () => {
    const dailyRecords = vi.fn<AdminApi["dailyRecords"]>().mockResolvedValue([
      {
        completion_id: "c1",
        account_id: PLAYER,
        nickname: "밤하늘지뢰",
        mistakes: 1,
        elapsed_ms: 83_456,
        completed_at: NOW - 600,
        invalidated: false,
      },
      {
        completion_id: "c2",
        account_id: PLAYER,
        nickname: "쿼카",
        mistakes: 0,
        elapsed_ms: 90_000,
        completed_at: NOW - 500,
        invalidated: true,
      },
    ]);
    const services = await show({ dailyRecords }, "/dailies", MODERATOR);
    await press(/2026-12-22 기록 보기/);
    await settled(() => undefined);
    const table = within(screen.getByRole("group", { name: /기록/ }));
    expect(table.getAllByRole("row")[2]!.textContent).toContain("무효화됨");
    await settled(() =>
      fireEvent.click(
        table.getByRole("button", { name: /밤하늘지뢰 기록 무효화/ }),
      ),
    );
    await choose("사유 코드", "cheating_suspected");
    await settled(() => fireEvent.click(submit("무효화")));
    expect(vi.mocked(services.api.command).mock.calls[0]![0].command).toEqual({
      kind: "daily_invalidate",
      completion_id: "c1",
      reason: "cheating_suspected",
    });
    expect(dailyRecords).toHaveBeenCalledTimes(2);
    await settled(() =>
      fireEvent.click(
        within(screen.getByRole("group", { name: /기록/ })).getByRole(
          "button",
          {
            name: /쿼카 기록 복원/,
          },
        ),
      ),
    );
    await choose("복원 사유", "issued_in_error");
    await settled(() => fireEvent.click(submit("복원")));
    expect(vi.mocked(services.api.command).mock.calls[1]![0].command).toEqual({
      kind: "daily_restore",
      completion_id: "c2",
      reason: "issued_in_error",
    });
  });

  it("shows a viewer the state without buttons", async () => {
    await show({}, "/dailies", VIEWER);
    await press(/2026-12-22 기록 보기/);
    await settled(() => undefined);
    const table = within(screen.getByRole("group", { name: /기록/ }));
    expect(table.getAllByRole("row")[1]!.textContent).toContain("순위 반영");
    expect(table.queryByRole("button")).toBeNull();
  });
});
