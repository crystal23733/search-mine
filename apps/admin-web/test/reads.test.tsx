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
import {
  DAILY,
  dashboardView,
  fakeServices,
  liveMatches,
  liveSnapshot,
  MATCH,
  reportSummary,
  NOW,
  PLAYER,
  sessionView,
  type FakeServices,
} from "./fakes";

async function show(api: Partial<AdminApi>, path: string) {
  const services = fakeServices(api, path);
  render(
    <App services={services} initialLocale="ko" onLocale={() => undefined} />,
  );
  await act(() => services.session.refresh());
  await settled(() => undefined);
  return services;
}
const settled = (action: () => unknown) =>
  act(async () => {
    action();
    await new Promise((done) => setTimeout(done));
  });
const title = () => screen.getByRole("heading", { level: 1 }).textContent;
const press = (name: string | RegExp) =>
  settled(() => fireEvent.click(screen.getByRole("button", { name })));
const tile = (name: string) =>
  screen.getByRole("group", { name }).textContent ?? "";
const row = (text: string | RegExp) => {
  const found = screen
    .getAllByRole("row")
    .find((item) =>
      typeof text === "string"
        ? item.textContent?.includes(text)
        : text.test(item.textContent ?? ""),
    );
  if (!found) throw new Error(`No row with ${String(text)}`);
  return found.textContent ?? "";
};
const tick = (services: FakeServices, milliseconds: number) =>
  settled(() => services.clock.advance(milliseconds));

describe("dashboard", () => {
  it("opens first and shows the game server's counts with when they were seen", async () => {
    const services = await show({}, "/");
    expect(title()).toBe("대시보드");
    expect(
      within(screen.getByRole("navigation"))
        .getByRole("link", { name: "대시보드" })
        .getAttribute("aria-current"),
    ).toBe("page");
    expect(services.api.dashboard).toHaveBeenCalledWith(false);
    expect(screen.getByText(/^관측 \d\d:\d\d:\d\d · 2초 전$/)).toBeTruthy();
    expect(tile("Readiness")).toContain("정상");
    expect(tile("입장")).toContain("열림");
    expect(tile("복구 격리")).toContain("해제 · 조회 가능");
    expect(tile("활성 매치")).toBe(
      "활성 매치511:1 38 · 봇 4 · 다인 9 · 준비 1",
    );
    expect(tile("연결")).toContain("214 / 512");
    expect(tile("대기열")).toContain("코드 방 2");
    expect(tile("방")).toContain("대기 11 · 진행 9");
    expect(tile("보드 풀")).toContain("92%준비 184 / 200");
    expect(tile("24시간 완료 매치")).toContain("1,284중단 17 · 신규 계정 0");
  });

  it("sums up maintenance, notices, switches and open reports, each with its page", async () => {
    const window = "9a000000-0000-4000-8000-000000000001";
    await show(
      {
        dashboard: async () =>
          dashboardView({
            service: {
              active_window: {
                id: window,
                starts_at: NOW - 120,
                ends_at: NOW + 600,
              },
              next_window: null,
              showing_notices: 2,
              scheduled_notices: 1,
              disabled_switches: ["player_reports", "ads"],
            },
            reports: reportSummary({ open: 5, overdue: 2 }),
          }),
      },
      "/",
    );
    const card = within(screen.getByRole("region", { name: "운영 상태" }));
    const part = (name: string) =>
      card.getByRole("group", { name }).textContent ?? "";
    expect(part("점검")).toMatch(
      /^점검진행 중\d{4}-\d\d-\d\d \d\d:\d\d:\d\d에 끝남/,
    );
    expect(card.getByRole("group", { name: "점검" }).className).toContain(
      "tile--warning",
    );
    expect(part("공지")).toContain("표시 중 2 · 예정 1");
    expect(part("기능 스위치")).toContain("2개 꺼짐신고 · 광고");
    expect(part("미처리 신고")).toContain("540시간 넘은 미처리 2");
    expect(
      card.getByRole("group", { name: "미처리 신고" }).className,
    ).toContain("tile--danger");
    expect(
      card.getAllByRole("link").map((link) => link.getAttribute("href")),
    ).toEqual(["/maintenance", "/notices", "/switches", "/reports"]);
  });

  it("says a quiet service is quiet, and a recovery hides the queue rather than emptying it", async () => {
    await show(
      {
        dashboard: async () =>
          dashboardView({
            recovery: "quarantined",
            service: {
              active_window: null,
              next_window: {
                id: "9a000000-0000-4000-8000-000000000002",
                starts_at: NOW + 3_600,
                ends_at: NOW + 7_200,
              },
              showing_notices: 0,
              scheduled_notices: 0,
              disabled_switches: [],
            },
            reports: null,
          }),
      },
      "/",
    );
    const card = within(screen.getByRole("region", { name: "운영 상태" }));
    const part = (name: string) =>
      card.getByRole("group", { name }).textContent ?? "";
    expect(part("점검")).toMatch(
      /^점검예정\d{4}-\d\d-\d\d \d\d:\d\d:\d\d에 시작/,
    );
    expect(part("공지")).toContain("표시 중 0 · 예정 0");
    expect(part("기능 스위치")).toBe("기능 스위치모두 켜짐");
    expect(part("미처리 신고")).toBe(
      "미처리 신고—복구 확인 중이라 표시하지 않음",
    );

    cleanup();
    await show(
      {
        dashboard: async () =>
          dashboardView({ reports: reportSummary({ open: 0, overdue: 0 }) }),
      },
      "/",
    );
    const quiet = within(screen.getByRole("region", { name: "운영 상태" }));
    expect(quiet.getByRole("group", { name: "점검" }).textContent).toBe(
      "점검예정 없음",
    );
    expect(
      quiet.getByRole("group", { name: "미처리 신고" }).className,
    ).not.toContain("tile--danger");
  });

  it("tells a maintenance window ahead from one under way", async () => {
    for (const [admission, text] of [
      ["scheduled", "점검 예정 · 아직 열림"],
      ["paused", "점검 중 · 새 입장 없음"],
    ] as const) {
      await show(
        {
          dashboard: async () =>
            dashboardView({
              live: {
                state: "available",
                observed_at: NOW - 2,
                snapshot: liveSnapshot({ observed_at: NOW - 2, admission }),
              },
            }),
        },
        "/",
      );
      expect(tile("입장")).toContain(text);
      cleanup();
    }
  });

  it("reads again every ten seconds in the background and marks a late or stale view", async () => {
    const dashboard = vi.fn(async () => dashboardView());
    const services = await show({ dashboard }, "/dashboard");
    dashboard.mockResolvedValue(
      dashboardView({
        live: {
          state: "available",
          observed_at: NOW - 25,
          snapshot: liveSnapshot({ observed_at: NOW - 25, queued: 9 }),
        },
      }),
    );
    await tick(services, 10_000);
    expect(dashboard).toHaveBeenLastCalledWith(true);
    expect(tile("대기열")).toContain("9");
    expect(screen.getByText(/· 35초 지연$/)).toBeTruthy();

    dashboard.mockRejectedValue(new AdminFailure("unavailable"));
    await tick(services, 10_000);
    expect(screen.getByText(/마지막으로 확인한 상태/)).toBeTruthy();
    expect(tile("대기열")).toContain("9");
    expect(screen.getByText(/· 45초 지연$/)).toBeTruthy();
  });

  it("waits while the tab is hidden and reads once as soon as it is shown again", async () => {
    const dashboard = vi.fn(async () => dashboardView());
    const services = await show({ dashboard }, "/dashboard");
    dashboard.mockClear();
    await settled(() => services.visibility.set(false));
    await tick(services, 30_000);
    expect(dashboard).not.toHaveBeenCalled();
    await settled(() => services.visibility.set(true));
    expect(dashboard).toHaveBeenCalledTimes(1);
    expect(dashboard).toHaveBeenLastCalledWith(true);
    await tick(services, 10_000);
    expect(dashboard).toHaveBeenCalledTimes(2);
  });

  it("stops watching the tab once the screen is left", async () => {
    const dashboard = vi.fn(async () => dashboardView());
    const services = await show({ dashboard }, "/dashboard");
    cleanup();
    dashboard.mockClear();
    await settled(() => services.visibility.set(false));
    await settled(() => services.visibility.set(true));
    await tick(services, 10_000);
    expect(dashboard).not.toHaveBeenCalled();
  });

  it("never shows zero for a number it does not have", async () => {
    await show(
      {
        dashboard: async () =>
          dashboardView({
            recovery: "quarantined",
            activity: null,
            weekly: [],
            returning: null,
            live: {
              state: "unavailable",
              observed_at: NOW - 100,
              snapshot: null,
            },
          }),
      },
      "/dashboard",
    );
    expect(
      screen.getByText(/^게임 서버 응답 없음 · 마지막 관측 \d\d:\d\d:\d\d$/),
    ).toBeTruthy();
    for (const name of ["활성 매치", "연결", "대기열", "방", "보드 풀"])
      expect(tile(name)).toBe(`${name}—자료 없음`);
    expect(tile("Readiness")).toContain("자료 없음");
    expect(tile("24시간 완료 매치")).toBe(
      "24시간 완료 매치—복구 확인 중이라 표시하지 않음",
    );
    expect(tile("복구 격리")).toContain("격리 중 · 이용자 조회 닫힘");
    expect(screen.getByText("아직 계산된 주가 없습니다.")).toBeTruthy();
    expect(
      screen.getByText("D7 재방문은 아직 계산되지 않았습니다."),
    ).toBeTruthy();
  });

  it("says when the game server was never seen", async () => {
    await show(
      {
        dashboard: async () =>
          dashboardView({
            live: { state: "unavailable", observed_at: null, snapshot: null },
          }),
      },
      "/dashboard",
    );
    expect(
      screen.getByText("게임 서버 응답 없음 · 관측 기록 없음"),
    ).toBeTruthy();
  });

  it("shows each metric with its sample, completeness and age", async () => {
    const base = dashboardView();
    await show(
      {
        dashboard: async () =>
          dashboardView({
            weekly: [
              { ...base.weekly[0]!, computed_at: NOW - 3_600 },
              base.weekly[1]!,
            ],
            returning: { ...base.returning!, retained: null, complete: false },
          }),
      },
      "/dashboard",
    );
    expect(row("2026-12-14")).toContain("412120900 / 138미완결 · 오래됨");
    expect(row("2026-12-07")).toContain("398101850 / 120완결");
    expect(screen.getByText("계산 중")).toBeTruthy();
    expect(
      screen.getByText(/코호트 2026-12-13 · 표본 86 · 미완결/),
    ).toBeTruthy();
  });

  it("gives the retention rate from its sample", async () => {
    await show({}, "/dashboard");
    expect(screen.getByText("31.4%")).toBeTruthy();
  });

  it("summarises the jobs, and a job that never ran is not a failure", async () => {
    await show({}, "/dashboard");
    expect(row("암호화 백업")).toContain("성공ok");
    expect(row("권리 원장")).toContain("기록 없음");
    expect(row("지표 집계")).toContain("실패pg_timeout");
  });
});

describe("live rooms and matches", () => {
  it("lists what is happening without a board, a gauge or an invitation code", async () => {
    const services = await show({}, "/live");
    expect(title()).toBe("실시간 방·매치");
    expect(screen.getByText("4b7d93").tagName).toBe("MARK");
    expect(row("4b7d93")).toContain("다인 · 3명03:12");
    const seats = within(screen.getByRole("list", { name: /4b7d93/ }));
    expect(
      seats.getByRole("link", { name: "밤하늘지뢰" }).getAttribute("href"),
    ).toBe(`/players/${PLAYER}`);
    expect(seats.getByText("닉네임 없음")).toBeTruthy();
    expect(seats.getByText("봇")).toBeTruthy();
    expect(row("주말 지뢰 모임")).toContain(
      "비공개주말 지뢰 모임3 / 4진행 중밤하늘지뢰",
    );
    // The owner may act on what is listed; the actions themselves are tested with reports.
    expect(
      screen.getByRole("button", { name: /4b7d93 무효 종료/ }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "주말 지뢰 모임 라운드 후 닫기" }),
    ).toBeTruthy();

    await tick(services, 10_000);
    expect(services.api.liveMatches).toHaveBeenLastCalledWith(undefined, true);
    expect(services.api.liveRooms).toHaveBeenLastCalledWith(undefined, true);
  });

  it("shows each seat's progress and whether it is away, as its opponents see it", async () => {
    await show({}, "/live");
    const seats = within(screen.getByRole("list", { name: /4b7d93/ }));
    expect(
      seats.getAllByRole("listitem").map((seat) => seat.textContent),
    ).toEqual([
      "밤하늘지뢰 · 열린 안전 칸 186 / 381",
      "닉네임 없음 · 열린 안전 칸 143 / 381 · 재연결 중",
      "봇 · 열린 안전 칸 90 / 381 · 나감",
    ]);
    expect(seats.getByText("재연결 중").className).toContain("warning");
  });

  it("shows no number when the game server sent no progress", async () => {
    const older = liveMatches();
    older.matches[0] = {
      ...older.matches[0]!,
      safe_cells: null,
      participants: older.matches[0]!.participants.map((seat) => ({
        ...seat,
        opened_safe: null,
        connection: null,
      })),
    };
    await show({ liveMatches: async () => older }, "/live");
    const seats = within(screen.getByRole("list", { name: /4b7d93/ }));
    expect(
      seats.getAllByRole("listitem").map((seat) => seat.textContent),
    ).toEqual([
      "밤하늘지뢰 · 열린 안전 칸 —",
      "닉네임 없음 · 열린 안전 칸 —",
      "봇 · 열린 안전 칸 —",
    ]);
  });

  it("pages through fifty at a time and keeps the page while refreshing", async () => {
    const pages = vi.fn<AdminApi["liveMatches"]>(async (cursor) =>
      liveMatches({ next: cursor ? null : MATCH }),
    );
    const services = await show({ liveMatches: pages }, "/live");
    const matches = within(screen.getByRole("region", { name: /진행 매치/ }));
    fireEvent.click(matches.getByRole("button", { name: "다음" }));
    await settled(() => undefined);
    expect(pages).toHaveBeenLastCalledWith(MATCH, false);
    await tick(services, 10_000);
    expect(pages).toHaveBeenLastCalledWith(MATCH, true);
    fireEvent.click(matches.getByRole("button", { name: "처음" }));
    await settled(() => undefined);
    expect(pages).toHaveBeenLastCalledWith(undefined, false);
  });

  it("explains a silent game server and a recovery check", async () => {
    await show(
      {
        liveMatches: vi
          .fn()
          .mockRejectedValue(new AdminFailure("live_unavailable")),
        liveRooms: vi.fn().mockRejectedValue(new AdminFailure("quarantined")),
      },
      "/live",
    );
    expect(screen.getByText(/게임 서버가 응답하지 않습니다/)).toBeTruthy();
    expect(screen.getByText(/복구한 데이터를 확인하는 중/)).toBeTruthy();
  });
});

describe("players", () => {
  it("searches only when asked and opens an account whose view is recorded", async () => {
    const services = await show({}, "/players");
    expect(title()).toBe("이용자 검색");
    expect(services.api.search).not.toHaveBeenCalled();
    fireEvent.input(screen.getByLabelText("검색어"), {
      target: { value: " 밤하 " },
    });
    await press("검색");
    expect(services.api.search).toHaveBeenCalledWith("밤하", undefined);
    expect(row("밤하늘지뢰")).toContain(`${PLAYER}2026-09-032026-12-20`);

    await settled(() =>
      fireEvent.click(screen.getByRole("link", { name: "밤하늘지뢰" })),
    );
    // The new screen asks once it is drawn; its answer is drawn after that.
    await settled(() => undefined);
    expect(services.navigation.current().pathname).toBe(`/players/${PLAYER}`);
    expect(title()).toBe("밤하늘지뢰");
    expect(services.api.account).toHaveBeenCalledWith(PLAYER);
    expect(screen.getByText(/이 열람은 감사 기록에 남습니다/)).toBeTruthy();
    expect(
      within(screen.getByRole("navigation"))
        .getByRole("link", { name: "이용자 검색" })
        .getAttribute("aria-current"),
    ).toBe("page");
    expect(row("4b7d93")).toContain("방 · 4명");
    expect(row("4b7d93")).toContain("승186클리어1");
    expect(row("1:1 · 봇")).toContain("무효—서버 오류—");
    expect(tile("공식 데일리 완료 (90일)")).toContain("23");
    expect(screen.getByText("이 화면에 없는 정보")).toBeTruthy();
  });

  it("keeps a running search's answer apart from a second submit", async () => {
    let answer: (value: Awaited<ReturnType<AdminApi["search"]>>) => void = () =>
      undefined;
    const search = vi.fn<AdminApi["search"]>(
      () => new Promise((resolve) => (answer = resolve)),
    );
    await show({ search }, "/players");
    const box = screen.getByLabelText("검색어");
    fireEvent.input(box, { target: { value: "밤하" } });
    await press("검색");
    fireEvent.input(box, { target: { value: "쿼카" } });
    await settled(() => fireEvent.submit(box.closest("form")!));
    expect(search).toHaveBeenCalledTimes(1);
    await settled(() =>
      answer({
        accounts: [
          {
            id: PLAYER,
            nickname: "밤하늘지뢰",
            created_on: "2026-09-03",
            last_seen_on: "2026-12-20",
          },
        ],
        match_id: null,
        next: null,
      }),
    );
    expect(
      screen.getByRole("region", { name: "“밤하” 검색 결과" }),
    ).toBeTruthy();
  });

  it("continues a search and offers the finished match it found", async () => {
    const search = vi.fn<AdminApi["search"]>(async (_, after) => ({
      accounts: after ? [] : [],
      match_id: after ? null : MATCH,
      next: after ? null : "next-page",
    }));
    const services = await show({ search }, "/players");
    fireEvent.input(screen.getByLabelText("검색어"), {
      target: { value: MATCH },
    });
    await press("검색");
    expect(
      screen.getByRole("link", { name: /매치 결과 보기/ }).getAttribute("href"),
    ).toBe(`/matches/${MATCH}`);
    await press("더 보기");
    expect(search).toHaveBeenLastCalledWith(MATCH, "next-page");
    expect(screen.queryByRole("button", { name: "더 보기" })).toBeNull();
    expect(services.api.account).not.toHaveBeenCalled();
  });

  it("tells no match from a query the server does not take", async () => {
    const search = vi
      .fn<AdminApi["search"]>()
      .mockResolvedValueOnce({ accounts: [], match_id: null, next: null })
      .mockRejectedValueOnce(new AdminFailure("invalid"));
    await show({ search }, "/players");
    fireEvent.input(screen.getByLabelText("검색어"), {
      target: { value: "없는이름" },
    });
    await press("검색");
    expect(screen.getByText("찾은 계정이 없습니다.")).toBeTruthy();
    await press("검색");
    expect(screen.getByText(/닉네임 앞 2~16자/)).toBeTruthy();
  });

  it("does not search for nothing", async () => {
    const services = await show({}, "/players");
    fireEvent.input(screen.getByLabelText("검색어"), {
      target: { value: "  " },
    });
    await press("검색");
    expect(services.api.search).not.toHaveBeenCalled();
  });

  it("says an account is gone rather than the console being down", async () => {
    await show(
      { account: vi.fn().mockRejectedValue(new AdminFailure("not_found")) },
      `/players/${PLAYER}`,
    );
    expect(screen.getByText(/찾을 수 없습니다. 삭제되었거나/)).toBeTruthy();
    expect(screen.queryByText(/목록을 새로 고쳤습니다/)).toBeNull();
  });

  it("opens only well-formed addresses", async () => {
    const services = await show({}, "/players/nope");
    expect(title()).toBe("없는 화면입니다.");
    expect(services.api.account).not.toHaveBeenCalled();
  });
});

describe("match detail", () => {
  it("names bots and deleted accounts and links the rest", async () => {
    const services = await show({}, `/matches/${MATCH}`);
    expect(services.api.matchDetail).toHaveBeenCalledWith(MATCH);
    expect(title()).toContain("4b7d93");
    expect(screen.getByText("방 · 3명")).toBeTruthy();
    expect(screen.getByText("05:12")).toBeTruthy();
    expect(screen.getByText("클리어")).toBeTruthy();
    expect(row("밤하늘지뢰")).toContain("1밤하늘지뢰승1861");
    expect(row("봇")).toContain("2봇패902 (공동)");
    expect(row("삭제된 계정")).toContain("3삭제된 계정———");
    expect(
      screen.getByRole("link", { name: "밤하늘지뢰" }).getAttribute("href"),
    ).toBe(`/players/${PLAYER}`);
  });
});

describe("daily", () => {
  it("reads a day's records only when that day is chosen", async () => {
    const services = await show({}, "/dailies");
    expect(row("2026-12-22")).toContain("32");
    expect(services.api.dailyRecords).not.toHaveBeenCalled();
    await press(/2026-12-22 기록 보기/);
    await settled(() => undefined);
    expect(services.api.dailyRecords).toHaveBeenCalledWith(DAILY);
    expect(row("1:23.456")).toContain("1밤하늘지뢰1:23.4561");
  });
});

describe("jobs", () => {
  it("shows the last success and failure of every job", async () => {
    await show({}, "/jobs");
    expect(title()).toBe("작업 현황");
    const backup = within(screen.getByRole("region", { name: "암호화 백업" }));
    expect(backup.getByText(/마지막 성공/)).toBeTruthy();
    expect(backup.queryByText(/마지막 실패/)).toBeNull();
    expect(
      within(screen.getByRole("region", { name: "권리 원장" })).getByText(
        "최근 90일 동안 기록이 없습니다. 실패가 아니라 아직 실행되지 않은 상태일 수 있습니다.",
      ),
    ).toBeTruthy();
    const metrics = within(screen.getByRole("region", { name: "지표 집계" }));
    expect(metrics.getAllByText("pg_timeout").length).toBeGreaterThan(0);
    expect(metrics.getByText("metrics_step")).toBeTruthy();
  });
});

describe("empty answers", () => {
  it("say so instead of showing an empty table", async () => {
    await show(
      {
        liveMatches: async () => ({ matches: [], next: null }),
        liveRooms: async () => ({ rooms: [], next: null }),
      },
      "/live",
    );
    expect(screen.getByText("진행 중인 매치가 없습니다.")).toBeTruthy();
    expect(screen.getByText("열린 방이 없습니다.")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("a daily list with nothing in it, and a day with no ranked record", async () => {
    await show({ dailies: async () => [] }, "/dailies");
    expect(screen.getByText("최근 데일리가 없습니다.")).toBeTruthy();
    cleanup();
    await show({ dailyRecords: async () => [] }, "/dailies");
    await press(/2026-12-22 기록 보기/);
    await settled(() => undefined);
    expect(screen.getByText("이 날의 순위 기록이 없습니다.")).toBeTruthy();
  });

  it("a player who played nothing in 90 days", async () => {
    await show(
      {
        account: async () => ({
          account: {
            id: PLAYER,
            nickname: null,
            created_on: "2026-09-03",
            last_seen_on: "2026-09-03",
          },
          matches: [],
          daily_records: 0,
          daily_invalidated: 0,
          sanctions: [],
        }),
      },
      `/players/${PLAYER}`,
    );
    expect(title()).toBe("닉네임 없음");
    expect(screen.getByText("최근 90일 매치가 없습니다.")).toBeTruthy();
    expect(tile("공식 데일리 완료 (90일)")).toContain("0");
  });
});

describe("menu", () => {
  it("lists the screens in working order for a viewer", async () => {
    const viewer = sessionView({
      role: "viewer",
      permissions: [
        "read_own_access",
        "manage_own_sessions",
        "manage_own_passkeys",
        "read_operations",
        "read_players",
      ],
    });
    await show({ session: async () => viewer }, "/dashboard");
    expect(
      within(screen.getByRole("navigation"))
        .getAllByRole("link")
        .map((link) => link.textContent),
    ).toEqual([
      "대시보드",
      "실시간 방·매치",
      "공지",
      "점검",
      "기능 스위치",
      "이용자 검색",
      "신고 큐",
      "데일리",
      "작업 현황",
      "내 계정",
    ]);
  });
});
