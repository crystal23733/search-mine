import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/preact";
import type { ComponentChildren } from "preact";
import { afterEach, expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../test/auth-ports";
import { dailyTestPorts } from "../../test/daily-ports";
import {
  ALL_ON,
  SERVICE_NOW,
  serviceAnswer,
  serviceStatusFake,
} from "../../test/service-status";
import { createI18n } from "../services/i18n";
import { createLearning } from "../services/learning";
import { createNavigation } from "../services/navigation";
import type {
  OnlineController,
  OnlineState,
} from "../services/online/controller";
import type { AppServices } from "../services/ports";
import { createPreferences } from "../services/preferences";
import { endText } from "../services/restriction";
import { RoomFailure } from "../services/rooms/types";
import { Ui } from "../ui/context";
import { FriendsPanel } from "./FriendsPanel";
import { QueuePanel } from "./QueuePanel";
import { RoomsPage } from "./RoomsPage";
import { App } from "../App";
import { OnlineFailure } from "../services/online/types";
import type { LobbyResponse } from "@liar/protocol";

afterEach(cleanup);

const ENDS = SERVICE_NOW + 3600;
const maintenance = serviceAnswer({
  maintenance: { starts_at: SERVICE_NOW - 60, ends_at: ENDS, active: true },
});
const off = (key: keyof typeof ALL_ON) =>
  serviceAnswer({ features: { ...ALL_ON, [key]: false } });

async function mount(
  children: ComponentChildren,
  service = serviceStatusFake(),
  extra: Partial<AppServices> = {},
) {
  const services: AppServices = {
    ...dailyTestPorts(),
    service,
    i18n: await createI18n("en"),
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning: createLearning(),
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
      command: vi.fn(async () => null),
      connect: vi.fn(async () => {
        throw Error();
      }),
    },
    ...extra,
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
      {children}
    </Ui.Provider>,
  );
  return { services, service, t };
}

function online(overrides: Partial<OnlineState> = {}): OnlineState {
  return {
    status: "ready",
    lobby: null,
    view: null,
    opponent: null,
    recording: null,
    error: null,
    restriction: null,
    working: false,
    pending: 0,
    waitMs: 7000,
    roomMs: 0,
    difficulty: null,
    reconnectMs: null,
    personalResult: null,
    resultLookup: "idle",
    ...overrides,
  };
}
const controller = {
  join: vi.fn(),
  cancel: vi.fn(),
  createRoom: vi.fn(),
  joinRoom: vi.fn(),
} as unknown as OnlineController;

/** A disabled button is described by the reason shown next to it. */
function reason(button: HTMLElement) {
  expect((button as HTMLButtonElement).disabled).toBe(true);
  const id = button.getAttribute("aria-describedby")!;
  return document.getElementById(id.split(" ")[0]!)?.textContent;
}

test("maintenance under way keeps quick match closed until its end, and the end opens it", async () => {
  const service = serviceStatusFake();
  service.answer(maintenance);
  const { t } = await mount(
    <QueuePanel
      controller={controller}
      state={online()}
      locked={false}
      nickname="me"
    />,
    service,
  );
  const find = screen.getByRole("button", { name: "Find an opponent" });
  expect(reason(find)).toBe(
    t("service.blocked.maintenance", { end: endText("en", ENDS)! }),
  );
  act(() => service.at(ENDS));
  expect((find as HTMLButtonElement).disabled).toBe(false);
  expect(find.getAttribute("aria-describedby")).toBeNull();
});

test("a switched-off quick match says so, and waiting without bots says a person is awaited", async () => {
  const service = serviceStatusFake();
  service.answer(off("quick_match"));
  const { t } = await mount(
    <QueuePanel
      controller={controller}
      state={online()}
      locked={false}
      nickname="me"
    />,
    service,
  );
  expect(reason(screen.getByRole("button", { name: "Find an opponent" }))).toBe(
    t("service.blocked.quick_match"),
  );
  cleanup();
  const waiting = serviceStatusFake();
  waiting.answer(off("bot_backfill"));
  await mount(
    <QueuePanel
      controller={controller}
      state={online({
        status: "waiting",
        lobby: {
          v: 1,
          server_time_ms: 0,
          state: {
            type: "queued",
            queue_id: "11111111-1111-4111-8111-111111111111",
            deadline_ms: 10_000,
            difficulty: "normal",
          },
        },
      })}
      locked={false}
      nickname="me"
    />,
    waiting,
  );
  expect(screen.getByText(t("service.noBots"))).toBeTruthy();
  expect(screen.queryByText(/bot joins|Bot in/i)).toBeNull();
  expect(screen.getByRole("button", { name: "Cancel waiting" })).toBeTruthy();
});

test("friend rooms switched off close both making and joining a room", async () => {
  const service = serviceStatusFake();
  service.answer(off("friend_rooms"));
  const { t } = await mount(
    <FriendsPanel
      controller={controller}
      state={online()}
      locked={false}
      nickname="me"
    />,
    service,
  );
  expect(reason(screen.getByRole("button", { name: "Create room" }))).toBe(
    t("service.blocked.friend_rooms"),
  );
  expect(
    (
      screen.getByRole("button", {
        name: t("friends.join"),
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
});

test("multiplayer rooms switched off close making and joining, and the empty list says why", async () => {
  const service = serviceStatusFake();
  service.answer(off("multiplayer_rooms"));
  const { t } = await mount(<RoomsPage />, service);
  await waitFor(() =>
    expect(screen.getByText(t("service.roomsOff"))).toBeTruthy(),
  );
  expect(screen.queryByText(t("rooms.empty"))).toBeNull();
  const create = screen
    .getAllByRole("button", { name: t("friends.create") })
    .at(-1)!;
  expect(reason(create)).toBe(t("service.blocked.multiplayer_rooms"));
  expect(
    (
      screen.getByRole("button", {
        name: t("friends.join"),
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
});

test("a room refused for maintenance says so and reads the state again", async () => {
  const account = authTestPorts(TEST_ACCOUNT, true);
  await account.auth.refresh();
  const learning = createLearning();
  learning.mark("skipped");
  const command = vi.fn(async () => {
    throw new RoomFailure("maintenance");
  });
  const { services, t } = await mount(<RoomsPage />, serviceStatusFake(), {
    ...account,
    learning,
    rooms: {
      list: vi.fn(async () => ({ rooms: [], next: null })),
      command,
      connect: vi.fn(async () => {
        throw Error();
      }),
    },
  });
  fireEvent.input(screen.getAllByRole("textbox")[0]!, {
    target: { value: "ABCD2345" },
  });
  fireEvent.submit(
    screen.getByRole("button", { name: t("friends.join") }).closest("form")!,
  );
  expect(await screen.findByText(t("service.refusedMaintenance"))).toBeTruthy();
  expect(command).toHaveBeenCalled();
  // Effects run after paint: the request follows the message.
  await waitFor(() => expect(services.service.refresh).toHaveBeenCalled());
  account.auth.dispose();
});

test("a quick match refused for maintenance says so and reads the state again", async () => {
  const account = authTestPorts(TEST_ACCOUNT, true);
  await account.auth.refresh();
  const learning = createLearning();
  learning.mark("skipped");
  const service = serviceStatusFake();
  const i18n = await createI18n("en");
  const services: AppServices = {
    ...dailyTestPorts(),
    ...account,
    service,
    i18n,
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
    online: {
      latestResult: vi.fn(),
      result: vi.fn(async () => {
        throw Error("unavailable");
      }),
      connect: vi.fn(async () => {
        throw Error("unavailable");
      }),
      lobby: vi.fn(async (_owner, command): Promise<LobbyResponse> => {
        if (command.type === "queue_join")
          throw new OnlineFailure("maintenance");
        return { v: 1, server_time_ms: 0, state: { type: "idle" } };
      }),
    },
  };
  window.history.replaceState(null, "", "/en/queue");
  const mounted = render(<App services={services} />);
  fireEvent.click(
    await screen.findByRole("button", { name: "Find an opponent" }),
  );
  expect(
    await screen.findByText(i18n.t("en", "service.refusedMaintenance")),
  ).toBeTruthy();
  expect(screen.queryByText(i18n.t("en", "queue.error"))).toBeNull();
  await waitFor(() => expect(service.refresh).toHaveBeenCalled());
  mounted.unmount();
  account.auth.dispose();
});
