import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/preact";
import type { RoomView } from "@liar/protocol";
import { expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../test/auth-ports";
import { dailyTestPorts } from "../../test/daily-ports";
import { serviceAnswer, serviceStatusFake } from "../../test/service-status";
import { createI18n } from "../services/i18n";
import { createLearning } from "../services/learning";
import { createNavigation } from "../services/navigation";
import type { AppServices } from "../services/ports";
import { createPreferences } from "../services/preferences";
import { RoomFailure } from "../services/rooms/types";
import { Ui } from "../ui/context";
import { RoomsPage } from "./RoomsPage";

const ROOM = "b0000000-0000-4000-8000-000000000001";
const ROUND = "b0000000-0000-4000-8000-000000000002";

function room(overrides: Partial<RoomView> = {}): RoomView {
  return {
    room_id: ROOM,
    revision: "4",
    code: "ABCD2345",
    options: { title: "Night owls", visibility: "public", capacity: 4 },
    phase: "waiting",
    own_seat: 1,
    host_seat: 0,
    members: [
      { seat: 0, nickname: "Host", ready: true, in_round: false },
      { seat: 1, nickname: "Me", ready: false, in_round: false },
      { seat: 3, nickname: "Rude", ready: true, in_round: false },
    ],
    round: null,
    expires_at_ms: null,
    ...overrides,
  };
}

async function mount(status: () => Promise<RoomView | null>, open = false) {
  const account = authTestPorts(TEST_ACCOUNT, true);
  await account.auth.refresh();
  const learning = createLearning();
  learning.mark("skipped");
  const services: AppServices = {
    ...dailyTestPorts(),
    ...account,
    service: (() => {
      const service = serviceStatusFake();
      if (open) service.answer(serviceAnswer());
      return service;
    })(),
    i18n: await createI18n("en"),
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning,
    practiceCore: async () => {
      throw Error();
    },
    trainingCore: async () => {
      throw Error();
    },
    boardRenderer: async () => {
      throw Error();
    },
    rooms: {
      list: vi.fn(async () => ({ rooms: [], next: null })),
      command: vi.fn(status),
      connect: vi.fn(async () => {
        throw Error();
      }),
    },
    reports: { send: vi.fn(async () => {}) },
  };
  const t = (key: Parameters<typeof services.i18n.t>[1], data = {}) =>
    services.i18n.t("en", key, data);
  render(
    <Ui.Provider
      value={{
        locale: "en",
        services,
        preferences: services.preferences.read(),
        selectLocale: () => {},
        t,
      }}
    >
      <RoomsPage />
    </Ui.Provider>,
  );
  return { t, account };
}

test("every other member can be reported from the room, and nobody reports themselves", async () => {
  const { account } = await mount(async () => room());
  expect(
    await screen.findByRole("button", { name: "Report Host" }),
  ).toBeTruthy();
  expect(screen.getByRole("button", { name: "Report Rude" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Report Me" })).toBeNull();
  account.auth.dispose();
});

test("no member can be reported while a round is played", async () => {
  const { t, account } = await mount(async () =>
    room({
      phase: "playing",
      members: [
        { seat: 0, nickname: "Host", ready: true, in_round: true },
        { seat: 1, nickname: "Me", ready: false, in_round: false },
      ],
    }),
  );
  expect(await screen.findByText(t("rooms.waitNext"))).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Report / })).toBeNull();
  account.auth.dispose();
});

test("a saved round's players can be reported from its results", async () => {
  const { t, account } = await mount(async () =>
    room({
      phase: "results",
      members: [
        { seat: 0, nickname: "Host", ready: false, in_round: true },
        { seat: 1, nickname: "Me", ready: false, in_round: true },
      ],
      round: { round_id: ROUND, seat: 2 },
      result_summary: {
        result: {
          reason: "clear",
          winner: 0,
          standings: [
            {
              seat: 0,
              nickname: "Host",
              rank: 1,
              opened_safe: 30,
              forfeited: false,
            },
            {
              seat: 2,
              nickname: "Me",
              rank: 2,
              opened_safe: 20,
              forfeited: false,
            },
          ],
        },
        recording: "saved",
      },
    }),
  );
  const results = within(
    (await screen.findByRole("heading", { name: t("rooms.results") })).closest(
      "section, article, div",
    ) as HTMLElement,
  );
  // The round's own button says which round it is about; the room list keeps its own.
  expect(
    results.getByRole("button", { name: "Report Host from this round" }),
  ).toBeTruthy();
  expect(results.queryByRole("button", { name: /Me/ })).toBeNull();
  expect(screen.getByRole("button", { name: "Report Host" })).toBeTruthy();
  account.auth.dispose();
});

test("a room an operator is closing says so, and a closed room says who closed it", async () => {
  const closing = await mount(async () =>
    room({
      phase: "playing",
      closing: true,
      members: [
        { seat: 0, nickname: "Host", ready: true, in_round: true },
        { seat: 1, nickname: "Me", ready: false, in_round: false },
      ],
    }),
  );
  await waitFor(() =>
    expect(screen.getByText(closing.t("rooms.closing"))).toBeTruthy(),
  );
  expect(
    screen.getByText(closing.t("rooms.closing")).closest("output"),
  ).not.toBeNull();
  closing.account.auth.dispose();
  cleanup();

  const closed = await mount(async () => {
    throw new RoomFailure("room_closed_by_operator");
  });
  expect(
    await screen.findByText(closed.t("rooms.closedByOperator")),
  ).toBeTruthy();
  closed.account.auth.dispose();
});

test("someone new in a reported member's seat can be reported again", async () => {
  let current = room();
  const { t, account } = await mount(async () => current, true);
  fireEvent.click(await screen.findByRole("button", { name: "Report Rude" }));
  fireEvent.click(
    screen.getByRole("radio", {
      name: t("restriction.reason.offensive_nickname"),
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: t("reports.submit") }));
  expect(
    await screen.findByRole("button", { name: "Rude reported" }),
  ).toBeTruthy();
  current = room({
    revision: "5",
    members: [
      ...room().members.slice(0, 2),
      { seat: 3, nickname: "Newcomer", ready: false, in_round: false },
    ],
  });
  const fresh = await screen.findByRole(
    "button",
    { name: "Report Newcomer" },
    { timeout: 3000 },
  );
  expect(fresh.getAttribute("aria-disabled")).toBeNull();
  account.auth.dispose();
});
