import { expect, test, vi } from "vitest";
import { createPlay } from "./play";

test("a game is in progress while any hold remains, and each hold releases once", () => {
  const play = createPlay();
  const listener = vi.fn();
  play.subscribe(listener);
  expect(play.read()).toBe(false);
  const first = play.hold(),
    second = play.hold();
  expect(play.read()).toBe(true);
  first();
  first();
  expect(play.read()).toBe(true);
  second();
  expect(play.read()).toBe(false);
  expect(listener).toHaveBeenCalledTimes(4);
});
