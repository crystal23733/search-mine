import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/preact";
import { expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../../test/auth-ports";
import { dailyTestPorts } from "../../../test/daily-ports";
import {
  ALL_ON,
  serviceAnswer,
  serviceStatusFake,
} from "../../../test/service-status";
import { createI18n } from "../../services/i18n";
import { createLearning } from "../../services/learning";
import { createNavigation } from "../../services/navigation";
import type { AppServices } from "../../services/ports";
import { createPreferences } from "../../services/preferences";
import { ReportFailure, type ReportPort } from "../../services/reports/types";
import type { ReportSubject } from "../../services/reports/subjects";
import { AccountRestricted } from "../../services/restriction";
import { Ui } from "../context";
import { ReportButton } from "./ReportButton";

const ROOM = "b0000000-0000-4000-8000-000000000001";
const subject: ReportSubject = {
  key: `room:${ROOM}:0`,
  context: { kind: "room", room_id: ROOM, seat: 0 },
  name: "Host",
  reasons: ["offensive_nickname", "offensive_room_name"],
};

async function mount(
  options: {
    send?: ReportPort["send"];
    signedIn?: boolean;
    online?: boolean;
    reports?: boolean;
    port?: boolean;
  } = {},
) {
  const {
    signedIn = true,
    online = true,
    reports = true,
    port = true,
  } = options;
  const account = authTestPorts(signedIn ? TEST_ACCOUNT : null, true);
  await account.auth.refresh();
  const base = dailyTestPorts();
  const send = vi.fn<ReportPort["send"]>(options.send ?? (async () => {}));
  const service = serviceStatusFake();
  service.answer(
    serviceAnswer({ features: { ...ALL_ON, player_reports: reports } }),
  );
  const services: AppServices = {
    ...base,
    ...account,
    service,
    offline: {
      ...base.offline,
      read: () => ({ ...base.offline.read(), online }),
    },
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
    ...(port ? { reports: { send } } : {}),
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
      <ReportButton subject={subject} name="Host" />
    </Ui.Provider>,
  );
  return { send, t, account };
}

const button = () => screen.getByRole("button", { name: "Report Host" });
const dialog = () => within(screen.getByRole("dialog"));

test("sends the reason chosen for the seat in its context and says only that it arrived", async () => {
  const { send, t, account } = await mount();
  fireEvent.click(button());
  expect(dialog().getByRole("heading").textContent).toBe("Report Host");
  expect(dialog().getByText(t("reports.privacy"))).toBeTruthy();
  // Only the reasons that fit this player are offered; nothing can be typed.
  expect(
    dialog()
      .getAllByRole("radio")
      .map((radio) => radio.closest("label")?.textContent),
  ).toEqual([
    t("restriction.reason.offensive_nickname"),
    t("restriction.reason.offensive_room_name"),
  ]);
  expect(dialog().queryByRole("textbox")).toBeNull();
  const submit = dialog().getByRole("button", { name: t("reports.submit") });
  expect((submit as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(
    dialog().getByRole("radio", {
      name: t("restriction.reason.offensive_room_name"),
    }),
  );
  fireEvent.click(submit);
  await waitFor(() =>
    expect(screen.getByRole("status").textContent).toBe(t("reports.accepted")),
  );
  expect(send).toHaveBeenCalledWith(
    { accountId: TEST_ACCOUNT.id, revision: account.auth.revision() },
    subject.context,
    "offensive_room_name",
    expect.any(AbortSignal),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  // The same player is not reported twice from this screen; focus can stay on it.
  const sent = screen.getByRole("button", { name: "Host reported" });
  expect(sent.textContent).toBe(t("reports.sent"));
  expect(sent.getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(sent);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(send).toHaveBeenCalledTimes(1);
});

test("a refusal keeps the dialog open with the reason, and nothing says what exists", async () => {
  for (const [code, key] of [
    ["not_found", "reports.error.not_found"],
    ["report_limit", "reports.error.report_limit"],
    ["rate_limited", "reports.error.rate_limited"],
    ["feature_disabled", "reports.error.unavailable"],
    ["unavailable", "reports.error.unavailable"],
    ["malformed", "reports.error.unavailable"],
    // A failed origin or proof check is not a missing player.
    ["forbidden", "reports.error.unavailable"],
    ["unauthorized", "reports.error.signIn"],
  ] as const) {
    const { t } = await mount({
      send: async () => {
        throw new ReportFailure(code);
      },
    });
    fireEvent.click(button());
    fireEvent.click(
      dialog().getByRole("radio", {
        name: t("restriction.reason.offensive_nickname"),
      }),
    );
    fireEvent.click(
      dialog().getByRole("button", { name: t("reports.submit") }),
    );
    await waitFor(() =>
      expect(dialog().getByRole("alert").textContent).toBe(t(key)),
    );
    expect(screen.queryByRole("status")).toBeNull();
    cleanup();
  }
});

test("a suspended reporter sees the suspension notice instead of a report", async () => {
  const { t } = await mount({
    send: async () => {
      throw new AccountRestricted({
        kind: "play_suspension",
        ends_at: null,
        reason: "abusive_play",
      });
    },
  });
  fireEvent.click(button());
  fireEvent.click(
    dialog().getByRole("radio", {
      name: t("restriction.reason.offensive_nickname"),
    }),
  );
  fireEvent.click(dialog().getByRole("button", { name: t("reports.submit") }));
  expect(
    await dialog().findByText(t("restriction.reason.abusive_play"), {
      exact: false,
    }),
  ).toBeTruthy();
});

test("a button that cannot be used says why, and opens nothing", async () => {
  for (const [options, key] of [
    [{ reports: false }, "reports.blocked.off"],
    [{ port: false }, "reports.blocked.off"],
    [{ signedIn: false }, "reports.blocked.signIn"],
    [{ online: false }, "reports.blocked.offline"],
  ] as const) {
    const { t } = await mount(options);
    const blocked = button() as HTMLButtonElement;
    expect(blocked.disabled).toBe(true);
    const note = document.getElementById(
      blocked.getAttribute("aria-describedby")!,
    );
    expect(note?.textContent).toBe(t(key));
    fireEvent.click(blocked);
    expect(screen.queryByRole("dialog")).toBeNull();
    cleanup();
  }
});
