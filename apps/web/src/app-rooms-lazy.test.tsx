import { dailyTestPorts } from "../test/daily-ports";
import { act, render, screen } from "@testing-library/preact";
import { expect, test, vi } from "vitest";
import { App } from "./App";
import { createI18n } from "./services/i18n";
import { createNavigation } from "./services/navigation";
import { createPreferences } from "./services/preferences";
import { createLearning } from "./services/learning";
import type { AppServices } from "./services/ports";

// The room screen brings the board, the combat HUD and the report button. It is read when a
// room is opened, not with the first screen.
const evaluated = vi.hoisted(() => ({ rooms: 0 }));
vi.mock("./pages/RoomsPage", async (original) => {
  evaluated.rooms += 1;
  return await original();
});

test("the room screen is read only when a room is opened, behind the loading notice", async () => {
  window.history.replaceState(null, "", "/en/");
  const learning = createLearning();
  learning.mark("skipped");
  const unavailable = async () => {
    throw new Error("unavailable");
  };
  const services: AppServices = {
    ...dailyTestPorts(),
    i18n: await createI18n("en"),
    navigation: createNavigation(window),
    preferences: createPreferences(),
    learning,
    trainingCore: unavailable,
    practiceCore: unavailable,
    boardRenderer: unavailable,
  };
  render(<App services={services} />);
  expect(await screen.findByRole("main")).toBeTruthy();
  expect(evaluated.rooms).toBe(0);
  act(() => services.navigation.go("/rooms"));
  expect(
    screen.getByRole("heading", { name: "Multiplayer rooms" }),
  ).toBeTruthy();
  expect(screen.getByRole("status").textContent).toBe("Preparing the board…");
  // No rooms port in this fake, so the loaded screen says online play is not answering.
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Online play could not respond. Check your connection and retry.",
  );
  expect(evaluated.rooms).toBe(1);
});
