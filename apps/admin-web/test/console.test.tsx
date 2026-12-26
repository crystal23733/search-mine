import type { AuditReconciliation } from "@liar/admin-protocol";
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/preact";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../src/App";
import { AdminFailure, type AdminApi } from "../src/services/api";
import { PasskeyFailure } from "../src/services/passkeys";
import {
  auditEvent,
  fakeServices,
  NOW,
  operatorView,
  OTHER,
  OWNER,
  sessionView,
  type FakeServices,
} from "./fakes";

async function start(services: FakeServices) {
  render(
    <App services={services} initialLocale="ko" onLocale={() => undefined} />,
  );
  await act(() => services.session.refresh());
  return services;
}
const show = (api: Partial<AdminApi>, path: string, passkeys = {}) =>
  start(fakeServices(api, path, passkeys));
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const title = () => screen.getByRole("heading", { level: 1 }).textContent;
/** Acts, then lets every request and passkey step that follows finish. */
const settled = (action: () => unknown) =>
  act(async () => {
    action();
    await new Promise((done) => setTimeout(done));
  });
const press = (name: string | RegExp) =>
  settled(() => fireEvent.click(button(name)));
const signedOut = {
  session: vi.fn().mockRejectedValue(new AdminFailure("unauthenticated")),
};

describe("signing in", () => {
  it("signs in with a passkey alone and opens the console", async () => {
    const session = vi
      .fn<AdminApi["session"]>()
      .mockRejectedValueOnce(new AdminFailure("unauthenticated"))
      .mockResolvedValue(sessionView());
    const services = await show({ session }, "/login");
    expect(document.title).toBe("운영자 로그인 · Liar Minesweeper");
    const steps = screen.getAllByRole("listitem");
    expect(steps).toHaveLength(2);
    expect(steps[1]!.getAttribute("aria-current")).toBe("step");
    expect(document.body.textContent).not.toMatch(/Google|openid/);
    await press("패스키로 로그인");
    expect(services.api.assertionOptions).toHaveBeenCalledWith();
    expect(services.api.signIn).toHaveBeenCalledWith(
      "answered:assertion-question",
    );
    await waitFor(() => expect(title()).toBe("대시보드"));
    expect(services.navigation.current().pathname).toBe("/dashboard");
  });

  it("says when a passkey cannot sign in, without saying whose it is", async () => {
    const signIn = vi
      .fn()
      .mockRejectedValue(new AdminFailure("passkey_rejected"));
    await show({ ...signedOut, signIn }, "/login");
    await press("패스키로 로그인");
    expect(screen.getByRole("alert").textContent).toBe(
      "이 패스키로는 로그인할 수 없습니다. 초대를 받았다면 초대 코드로 등록하세요.",
    );
    expect(button("패스키로 로그인")).toBeTruthy();
  });

  it("does not repeat words from an old provider address", async () => {
    await show(signedOut, "/login?result=denied");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(title()).toBe("운영자 로그인");
  });

  it("sends an invitation code and explains a refusal", async () => {
    const redeemInvitation = vi
      .fn()
      .mockRejectedValue(new AdminFailure("invitation_invalid"));
    await show({ ...signedOut, redeemInvitation }, "/login");
    await press("초대 코드로 등록");
    fireEvent.input(screen.getByLabelText("초대 코드"), {
      target: { value: "abcde" },
    });
    await press("다음");
    expect(redeemInvitation).toHaveBeenCalledWith("abcde");
    expect(screen.getByRole("alert").textContent).toContain(
      "사용할 수 없는 초대 코드",
    );
    await press("로그인으로 돌아가기");
    expect(title()).toBe("운영자 로그인");
  });

  it("registers a new operator from an invitation with a name and a device", async () => {
    const session = vi
      .fn<AdminApi["session"]>()
      .mockRejectedValueOnce(new AdminFailure("unauthenticated"))
      .mockResolvedValue(sessionView());
    const services = await show({ session }, "/login");
    await press("초대 코드로 등록");
    fireEvent.input(screen.getByLabelText("초대 코드"), {
      target: { value: "ABCDE-FGHJK-LMNPQ-RSTUV" },
    });
    await press("다음");
    expect(services.api.redeemInvitation).toHaveBeenCalledWith(
      "ABCDE-FGHJK-LMNPQ-RSTUV",
    );
    expect(title()).toBe("운영자 등록");
    const steps = screen.getAllByRole("listitem");
    expect(steps.map((step) => step.getAttribute("aria-current"))).toEqual([
      null,
      null,
      "step",
    ]);
    fireEvent.input(screen.getByLabelText("표시 이름"), {
      target: { value: "야간 담당" },
    });
    fireEvent.input(screen.getByLabelText("이 기기의 이름"), {
      target: { value: "노트북" },
    });
    await press("패스키 등록");
    expect(services.api.enrollmentOptions).toHaveBeenCalledWith("야간 담당");
    expect(services.api.enroll).toHaveBeenCalledWith({
      display_name: "야간 담당",
      passkey_label: "노트북",
      credential: "created:registration-question",
    });
    await waitFor(() => expect(title()).toBe("대시보드"));
  });

  it("starts over when the enrollment took too long or on request", async () => {
    const enrollmentOptions = vi
      .fn()
      .mockRejectedValue(new AdminFailure("passkey_rejected"));
    await show({ ...signedOut, enrollmentOptions }, "/login");
    await press("초대 코드로 등록");
    fireEvent.input(screen.getByLabelText("초대 코드"), {
      target: { value: "ABCDE-FGHJK-LMNPQ-RSTUV" },
    });
    await press("다음");
    fireEvent.input(screen.getByLabelText("표시 이름"), {
      target: { value: "야간 담당" },
    });
    fireEvent.input(screen.getByLabelText("이 기기의 이름"), {
      target: { value: "노트북" },
    });
    await press("패스키 등록");
    expect(screen.getByRole("alert").textContent).toContain(
      "등록 시간이 지났습니다",
    );
    expect(title()).toBe("초대 코드로 등록");
    await press("로그인으로 돌아가기");
    expect(button("패스키로 로그인")).toBeTruthy();
  });

  it("does not claim a private network during local development", async () => {
    await show(
      { ...signedOut, entry: async () => ({ environment: "development" }) },
      "/login",
    );
    expect(screen.getByText("로컬 개발 환경")).toBeTruthy();
    expect(screen.queryByText("사설망 연결됨")).toBeNull();
  });
});

describe("console", () => {
  it("shows an outage instead of a sign-in form, and tries again", async () => {
    const session = vi
      .fn<AdminApi["session"]>()
      .mockRejectedValueOnce(new AdminFailure("unavailable"))
      .mockResolvedValue(sessionView());
    await show({ session }, "/me");
    expect(screen.getByRole("alert").textContent).toContain(
      "운영자 서버에 연결할 수 없습니다",
    );
    expect(screen.queryByText("패스키로 로그인")).toBeNull();
    await press("다시 시도");
    expect(title()).toBe("내 계정");
  });

  it("offers only the screens this role may open", async () => {
    const viewer = sessionView({
      role: "viewer",
      permissions: ["read_own_access"],
    });
    const services = await show({ session: async () => viewer }, "/operators");
    const links = () =>
      within(screen.getByRole("navigation")).getAllByRole("link");
    expect(links().map((link) => link.textContent)).toEqual(["내 계정"]);
    expect(title()).toBe("이 화면을 볼 권한이 없습니다.");
    expect(services.api.operators).not.toHaveBeenCalled();
    await press("내 계정으로 이동");
    expect(title()).toBe("내 계정");
  });

  it("says when an address does not exist", async () => {
    await show({}, "/nothing");
    expect(title()).toBe("없는 화면입니다.");
  });

  it("counts both limits down and warns while the server is unreachable", async () => {
    const session = vi.fn(async () => sessionView());
    const { clock } = await show({ session }, "/me");
    expect(
      screen.getByText("유휴 만료까지 30분 · 절대 만료 12:00 남음"),
    ).toBeTruthy();
    session.mockRejectedValue(new AdminFailure("unavailable"));
    await settled(() => clock.advance(180_000));
    expect(
      screen.getByText("유휴 만료까지 27분 · 절대 만료 11:57 남음"),
    ).toBeTruthy();
    expect(screen.getByText(/마지막으로 확인한 상태/)).toBeTruthy();
  });

  it("returns to signing in when the session ends, and when it is closed", async () => {
    const services = await show({}, "/audit");
    await act(() => services.session.refused());
    expect(
      screen.getByText("세션이 끝났습니다. 다시 로그인하세요."),
    ).toBeTruthy();
    await act(() => services.session.refresh());
    await press("로그아웃");
    expect(title()).toBe("운영자 로그인");
    expect(screen.queryByText(/세션이 끝났습니다/)).toBeNull();
  });

  it("stays signed in when signing out failed", async () => {
    await show(
      { signOut: vi.fn().mockRejectedValue(new AdminFailure("unavailable")) },
      "/me",
    );
    await press("로그아웃");
    expect(screen.getByRole("alert").textContent).toContain(
      "로그아웃하지 못했습니다",
    );
  });

  it("switches language without leaving the page", async () => {
    await show({}, "/operators");
    await press("English");
    expect(title()).toBe("Operators");
    expect(document.documentElement.lang).toBe("en");
  });
});

describe("operators", () => {
  const dialog = () => within(screen.getByRole("dialog"));

  it("offers no change to oneself, and only a rejoin invitation to a disabled operator", async () => {
    const disabled = operatorView({
      status: "disabled",
      disabled_at: NOW,
      display_name: "퇴사자",
    });
    await show(
      {
        operators: async () => [
          operatorView({ id: OWNER, display_name: "나자신" }),
          disabled,
        ],
      },
      "/operators",
    );
    expect(
      screen.queryByRole("button", { name: /역할 변경|비활성화/ }),
    ).toBeNull();
    expect(screen.getByText(/비활성 · /)).toBeTruthy();
    const row = screen.getByRole("row", { name: /퇴사자/ });
    expect(within(row).getByRole("button").textContent).toBe("복귀 초대");
  });

  it("invites a disabled operator back to the same record with a code shown once", async () => {
    const disabled = operatorView({
      status: "disabled",
      disabled_at: NOW,
      display_name: "퇴사자",
      role: "viewer",
    });
    const services = await show(
      { operators: async () => [operatorView({ id: OWNER }), disabled] },
      "/operators",
    );
    await press("퇴사자 복귀 초대");
    expect(dialog().getByRole("heading").textContent).toBe(
      "퇴사자 계정을 다시 초대할까요?",
    );
    expect(dialog().getByText(/예전 패스키/).textContent).toBe(
      "코드로 새 패스키를 등록하면 이 기록으로 돌아오고 예전 패스키는 지워집니다.",
    );
    expect(
      dialog().getByLabelText<HTMLSelectElement>("돌아올 역할").value,
    ).toBe("viewer");
    await press("복귀 코드 만들기");
    expect(services.api.invite).toHaveBeenCalledWith("viewer", disabled.id);
    expect(screen.getByText("ABCDE-FGHJK-LMNPQ-RSTUV")).toBeTruthy();
  });

  it("tells others that only an owner brings a disabled operator back", async () => {
    const viewer = sessionView({
      role: "moderator",
      permissions: ["read_own_access", "read_operators"],
    });
    await show(
      {
        session: async () => viewer,
        operators: async () => [
          operatorView({
            status: "disabled",
            disabled_at: NOW,
            display_name: "퇴사자",
          }),
        ],
      },
      "/operators",
    );
    const row = screen.getByRole("row", { name: /퇴사자/ });
    expect(within(row).queryByRole("button")).toBeNull();
    expect(
      within(row).getByText(
        "owner가 복귀 초대를 보내면 이 기록으로 돌아옵니다",
      ),
    ).toBeTruthy();
  });

  it("tells before disabling how the operator can come back", async () => {
    await show({}, "/operators");
    await press("야간 담당 비활성화");
    expect(dialog().getByText(/복귀 초대/).textContent).toBe(
      "되돌리려면 이 목록에서 복귀 초대를 보내세요. 새 패스키를 등록하면 이 기록으로 돌아오고 예전 패스키는 지워집니다. 감사 기록은 그대로 남습니다.",
    );
  });

  it("asks for a passkey before a change and sends the revision that was shown", async () => {
    let reauth: number | null = null;
    const reauthenticate = vi.fn(async () => {
      reauth = NOW + 300;
    });
    const services = await show(
      {
        session: vi.fn(async () => sessionView({ reauth_until: reauth })),
        reauthenticate,
      },
      "/operators",
    );
    await press("야간 담당 역할 변경");
    const submit = () =>
      dialog().getByRole("button", { name: "역할 변경" }) as HTMLButtonElement;
    fireEvent.change(dialog().getByLabelText("새 역할"), {
      target: { value: "owner" },
    });
    expect(submit().disabled).toBe(true);
    expect(dialog().getByText(/owner는 다른 운영자를 추가/)).toBeTruthy();
    await press("패스키로 재인증");
    expect(reauthenticate).toHaveBeenCalledWith("answered:reauth-question");
    expect(submit().disabled).toBe(false);
    await settled(() => fireEvent.click(submit()));
    expect(services.api.changeRole).toHaveBeenCalledWith(OTHER, {
      role: "owner",
      revision: 3,
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(
      screen.getByText("야간 담당 계정의 역할을 owner(으)로 바꿨습니다."),
    ).toBeTruthy();
  });

  it("keeps the dialog open and reloads the list when someone else was first", async () => {
    const operators = vi
      .fn<AdminApi["operators"]>()
      .mockResolvedValueOnce([operatorView()])
      .mockResolvedValue([operatorView({ revision: 4 })]);
    const disable = vi
      .fn<AdminApi["disable"]>()
      .mockRejectedValueOnce(new AdminFailure("conflict"))
      .mockResolvedValue(undefined);
    await show({ operators, disable }, "/operators");
    await press("야간 담당 비활성화");
    const confirm = async () =>
      settled(() =>
        fireEvent.click(dialog().getByRole("button", { name: "비활성화" })),
      );
    await confirm();
    expect(dialog().getByRole("alert").textContent).toContain(
      "다른 변경과 겹쳐",
    );
    await confirm();
    expect(disable.mock.calls).toEqual([
      [OTHER, 3],
      [OTHER, 4],
    ]);
  });

  it("explains a cancelled passkey check inside the dialog", async () => {
    await show(
      { session: async () => sessionView({ reauth_until: null }) },
      "/operators",
      {
        get: vi.fn().mockRejectedValue(new PasskeyFailure("cancelled")),
      },
    );
    await press("운영자 초대");
    await press("패스키로 재인증");
    expect(dialog().getByRole("alert").textContent).toContain("취소되었거나");
    await settled(() =>
      fireEvent.click(dialog().getByRole("button", { name: "취소" })),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("stays open when the browser closes it while a change is being sent", async () => {
    let refuse: (reason: unknown) => void = () => undefined;
    const disable = vi.fn(
      () => new Promise<void>((_, reject) => (refuse = reject)),
    );
    await show({ disable }, "/operators");
    await press("야간 담당 비활성화");
    await settled(() =>
      fireEvent.click(dialog().getByRole("button", { name: "비활성화" })),
    );
    // A second Escape closes a modal even though the first one was refused.
    const element = screen.getByRole<HTMLDialogElement>("dialog");
    const escape = () =>
      settled(() => {
        element.close();
        fireEvent(element, new Event("close"));
      });
    await escape();
    expect(element.open).toBe(true);
    await settled(() => refuse(new AdminFailure("last_owner")));
    expect(dialog().getByRole("alert")).toBeTruthy();
    await escape();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows an invitation code once and copies it", async () => {
    const services = await show({}, "/operators");
    await press("운영자 초대");
    fireEvent.change(dialog().getByLabelText("역할"), {
      target: { value: "moderator" },
    });
    await press("초대 코드 만들기");
    expect(services.api.invite).toHaveBeenCalledWith("moderator");
    expect(screen.getByText("ABCDE-FGHJK-LMNPQ-RSTUV")).toBeTruthy();
    await press("복사");
    expect(services.copy).toHaveBeenCalledWith("ABCDE-FGHJK-LMNPQ-RSTUV");
    expect(screen.getByText("복사했습니다")).toBeTruthy();
    vi.mocked(services.copy).mockRejectedValueOnce(new Error("blocked"));
    await press("복사");
    expect(screen.getByText(/복사하지 못했습니다/)).toBeTruthy();
    await press("닫기");
    expect(screen.queryByText("ABCDE-FGHJK-LMNPQ-RSTUV")).toBeNull();
  });

  it("a list that could not be loaded never looks empty", async () => {
    const operators = vi
      .fn<AdminApi["operators"]>()
      .mockRejectedValueOnce(new AdminFailure("unavailable"))
      .mockResolvedValue([operatorView()]);
    await show({ operators }, "/operators");
    expect(screen.getByRole("alert")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
    await press("다시 시도");
    expect(screen.getByRole("table")).toBeTruthy();
  });
});

describe("my account", () => {
  it("adds a passkey under the chosen name", async () => {
    const services = await show({}, "/me");
    await press("패스키 추가");
    const dialog = within(screen.getByRole("dialog"));
    const add = dialog.getByRole("button", {
      name: "패스키 추가",
    }) as HTMLButtonElement;
    expect(add.disabled).toBe(true);
    fireEvent.input(dialog.getByLabelText("이 기기의 이름"), {
      target: { value: "휴대폰" },
    });
    await settled(() => fireEvent.click(add));
    expect(services.api.addPasskey).toHaveBeenCalledWith({
      label: "휴대폰",
      credential: "created:passkey-question",
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(services.api.passkeys).toHaveBeenCalledTimes(2);
  });

  it("removes a passkey only after confirming, and never the last one", async () => {
    const services = await show({}, "/me");
    await press("노트북 삭제");
    expect(screen.getByText("노트북 패스키를 삭제할까요?")).toBeTruthy();
    vi.mocked(services.api.passkeys).mockResolvedValue([
      { id: "p2", label: "보안 키", created_at: NOW, last_used_at: NOW },
    ]);
    await settled(() =>
      fireEvent.click(
        within(screen.getByRole("dialog")).getByRole("button", {
          name: "삭제",
        }),
      ),
    );
    expect(services.api.removePasskey).toHaveBeenCalledWith("p1");
    expect(screen.queryByRole("button", { name: /삭제/ })).toBeNull();
    expect(screen.getByText("마지막 패스키는 삭제할 수 없습니다")).toBeTruthy();
  });

  it("ends another session but not this one", async () => {
    const services = await show({}, "/me");
    expect(screen.getAllByRole("button", { name: /종료/ })).toHaveLength(1);
    await press(/다른 기기 s2 종료/);
    expect(services.api.revokeSession).toHaveBeenCalledWith("s2");
    expect(screen.getByText("세션을 종료했습니다.")).toBeTruthy();
    vi.mocked(services.api.revokeSession).mockRejectedValueOnce(
      new AdminFailure("not_found"),
    );
    await press(/다른 기기 s2 종료/);
    expect(screen.getByRole("alert").textContent).toContain(
      "대상을 찾을 수 없습니다",
    );
    expect(screen.queryByText("세션을 종료했습니다.")).toBeNull();
  });
});

describe("audit reconciliation", () => {
  const card = () =>
    within(screen.getByRole("region", { name: "감사 대조 · 최근 7일" }));
  const matched = () => card().getByRole("group", { name: "일치" });
  const week = (change: Partial<AuditReconciliation>) =>
    vi.fn<AdminApi["reconciliation"]>(async () => ({
      now: NOW,
      from: NOW - 7 * 86_400 + 60,
      until: NOW - 60,
      receipts: 4,
      audited: 4,
      missing: [],
      ...change,
    }));

  it("lists the week's applied commands that have no succeeded audit, oldest first", async () => {
    const reconciliation = week({
      receipts: 5,
      audited: 2,
      missing: [
        {
          command_key: "c0000000-0000-4000-8000-000000000001",
          command_kind: "match_void",
          accepted_at: NOW - 5 * 86_400,
        },
        {
          command_key: "c0000000-0000-4000-8000-000000000002",
          command_kind: "report_resolve",
          accepted_at: NOW - 4 * 3_600,
        },
      ],
    });
    await show({ reconciliation }, "/audit");
    expect(reconciliation).toHaveBeenCalledTimes(1);
    expect(matched().textContent).toBe("일치40%receipt 5건 · 성공 감사 2건");
    expect(matched().className).toContain("tile--danger");
    const table = within(
      card().getByRole("group", { name: "성공 감사가 없는 명령" }),
    );
    const rows = table.getAllByRole("row").slice(1);
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringMatching(/^match_void\d{4}-\d\d-\d\d .*c0000000…$/),
      expect.stringMatching(/^report_resolve\d{4}-\d\d-\d\d .*c0000000…$/),
    ]);
    // Two are listed of three missing: the rest is said, not hidden.
    expect(card().getByText("그 밖에 1건 더")).toBeTruthy();
    expect(card().getByText(/콘솔 서버를 다시 시작하면/)).toBeTruthy();

    reconciliation.mockResolvedValue({
      now: NOW,
      from: NOW - 7 * 86_400 + 60,
      until: NOW - 60,
      receipts: 5,
      audited: 5,
      missing: [],
    });
    await press("다시 대조");
    expect(reconciliation).toHaveBeenCalledTimes(2);
    expect(matched().textContent).toBe("일치100%receipt 5건 · 성공 감사 5건");
    expect(matched().className).toContain("tile--good");
    expect(card().queryByRole("table")).toBeNull();
  });

  it("does not call a week without commands a full match", async () => {
    await show({ reconciliation: week({ receipts: 0, audited: 0 }) }, "/audit");
    expect(matched().textContent).toBe("일치대조할 명령 없음");
    expect(matched().className).not.toContain("tile--good");
  });

  it("is only for those who read everyone's audit", async () => {
    const reconciliation = week({});
    await show(
      {
        reconciliation,
        session: async () =>
          sessionView({
            role: "moderator",
            permissions: [
              "read_own_access",
              "manage_own_sessions",
              "manage_own_passkeys",
              "read_operations",
              "read_players",
              "read_own_audit",
              "issue_sanctions",
            ],
          }),
      },
      "/audit",
    );
    expect(title()).toBe("감사 로그");
    expect(reconciliation).not.toHaveBeenCalled();
    expect(
      screen.queryByRole("region", { name: "감사 대조 · 최근 7일" }),
    ).toBeNull();
  });
});

describe("audit log", () => {
  let audit: ReturnType<typeof vi.fn<AdminApi["audit"]>>;
  const rows = () => screen.queryAllByRole("row").slice(1);
  beforeEach(() => {
    audit = vi.fn<AdminApi["audit"]>(async () => ({
      events: [auditEvent()],
      next_before: null,
    }));
  });

  it("describes known and unknown records without guessing", async () => {
    audit.mockResolvedValue({
      events: [
        auditEvent({
          action: "request.denied",
          outcome: "denied",
          reason_code: "role_required",
          target_kind: "permission",
          target_ref: "manage_operators",
        }),
        auditEvent({
          operator_id: null,
          operator_name: null,
          action: "login.denied",
        }),
        auditEvent({
          action: "future.action",
          reason_code: "future_reason",
          target_kind: "future",
          target_ref: "12345678-rest",
        }),
        auditEvent({
          action: "operator.role_changed",
          detail: { from: "viewer", to: "owner" },
        }),
      ],
      next_before: null,
    });
    await show({ audit }, "/audit");
    const [denied, anonymous, unknown, change] = rows().map(
      (row) => row.textContent,
    );
    expect(denied).toContain("거절 · 역할 부족");
    expect(denied).toContain("manage_operators");
    expect(anonymous).toContain("로그인 전");
    expect(unknown).toContain("future.action");
    expect(unknown).toContain("future_reason");
    expect(unknown).not.toContain("rest");
    expect(change).toContain("viewer → owner");
  });

  it("names the reasons of report decisions and of a voided match", async () => {
    audit.mockResolvedValue({
      events: [
        auditEvent({
          action: "report.resolve",
          reason_code: "insufficient_evidence",
          target_kind: "report",
          detail: { result: "applied" },
        }),
        auditEvent({
          action: "match.void",
          reason_code: "stuck_match",
          target_kind: "match",
          detail: { result: "conflict" },
        }),
        auditEvent({
          action: "room.close",
          reason_code: "offensive_room_name",
          target_kind: "room",
          detail: { result: "applied" },
        }),
      ],
      next_before: null,
    });
    await show({ audit }, "/audit");
    const [report, match, room] = rows().map((row) => row.textContent);
    expect(report).toContain("신고 처리");
    expect(report).toContain("근거 부족");
    expect(match).toContain("진행 불가");
    expect(room).toContain("방 닫기");
    expect(room).toContain("부적절한 방 이름");
  });

  it("asks the server for each filter and includes the whole last day", async () => {
    await show({ audit }, "/audit");
    const choose = async (label: string, value: string) =>
      settled(() =>
        fireEvent.change(screen.getByLabelText(label), { target: { value } }),
      );
    await choose("동작", "login.denied");
    await choose("결과", "denied");
    await choose("운영자", OTHER);
    await choose("시작일", "2027-01-15");
    await choose("종료일", "2027-01-15");
    const last = audit.mock.lastCall![0];
    expect(last).toMatchObject({
      action: "login.denied",
      outcome: "denied",
      operator: OTHER,
    });
    expect(last.until! - last.from!).toBe(86_400);
    await press("필터 지우기");
    expect(Object.values(audit.mock.lastCall![0]).filter(Boolean)).toEqual([]);
  });

  it("continues from the last record and drops older rows when a filter changes", async () => {
    audit
      .mockResolvedValueOnce({
        events: [auditEvent()],
        next_before: "cursor-1",
      })
      .mockResolvedValueOnce({ events: [auditEvent()], next_before: null });
    await show({ audit }, "/audit");
    await press("이전 기록 더 보기");
    expect(audit.mock.lastCall![0]).toMatchObject({ before: "cursor-1" });
    expect(rows()).toHaveLength(2);
    expect(
      screen.queryByRole("button", { name: "이전 기록 더 보기" }),
    ).toBeNull();
    audit.mockResolvedValueOnce({ events: [], next_before: null });
    await settled(() =>
      fireEvent.change(screen.getByLabelText("결과"), {
        target: { value: "failed" },
      }),
    );
    // The filter takes effect after the page has rendered it.
    await waitFor(() => expect(rows()).toHaveLength(0));
    expect(screen.getByText("조건에 맞는 기록이 없습니다.")).toBeTruthy();
  });

  it("does not add older rows that arrive after the filter changed", async () => {
    let arrive: (page: Awaited<ReturnType<AdminApi["audit"]>>) => void = () =>
      undefined;
    audit
      .mockResolvedValueOnce({
        events: [auditEvent()],
        next_before: "cursor-1",
      })
      .mockImplementationOnce(() => new Promise((done) => (arrive = done)));
    await show({ audit }, "/audit");
    await press("이전 기록 더 보기");
    await settled(() =>
      fireEvent.change(screen.getByLabelText("결과"), {
        target: { value: "denied" },
      }),
    );
    await settled(() =>
      arrive({ events: [auditEvent(), auditEvent()], next_before: null }),
    );
    expect(rows()).toHaveLength(1);
  });

  it("waits for the filtered records before continuing them", async () => {
    audit
      .mockResolvedValueOnce({
        events: [auditEvent()],
        next_before: "cursor-1",
      })
      .mockImplementationOnce(() => new Promise(() => undefined));
    await show({ audit }, "/audit");
    await settled(() =>
      fireEvent.change(screen.getByLabelText("결과"), {
        target: { value: "denied" },
      }),
    );
    await waitFor(() => expect(audit).toHaveBeenCalledTimes(2));
    const older = button("이전 기록 더 보기") as HTMLButtonElement;
    expect(older.disabled).toBe(true);
  });

  it("shows a moderator only their own records and no operator filter", async () => {
    const moderator = sessionView({
      role: "moderator",
      permissions: ["read_own_access", "read_own_audit"],
    });
    const services = await show(
      { audit, session: async () => moderator },
      "/audit",
    );
    expect(screen.getByText(/내 기록만 표시됩니다/)).toBeTruthy();
    expect(screen.queryByLabelText("운영자")).toBeNull();
    expect(services.api.operators).not.toHaveBeenCalled();
  });
});
