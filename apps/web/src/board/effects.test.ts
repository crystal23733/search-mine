import { expect, test } from "vitest";
import type { PublicCell, OwnBoard } from "@liar/protocol";
import { publicBoardEffects } from "./effects";
const board = (cells: PublicCell[], correct = 0): OwnBoard => ({
  cells,
  gauge: 0,
  stun_ms: 0,
  history: [],
  stats: {
    mistakes: 0,
    accusation_attempts: correct,
    correct_accusations: correct,
  },
});
const closed: PublicCell = {
  cell: 0,
  state: "closed",
  number: null,
  flagged: false,
};
const safe: PublicCell = { ...closed, state: "safe", number: 3 };
test("effects only follow observed cell changes, not initial, duplicate, or ordinary number appearance", () => {
  const start = board([closed]);
  expect(publicBoardEffects(undefined, start)).toEqual([]);
  expect(publicBoardEffects(start, board([{ ...closed }]))).toEqual([]);
  expect(publicBoardEffects(start, board([safe]))).toEqual([
    { kind: "open", cell: 0 },
  ]);
  expect(
    publicBoardEffects(board([safe]), board([{ ...safe, number: 4 }])),
  ).toEqual([]);
  expect(
    publicBoardEffects(board([safe]), board([{ ...safe, number: 4 }], 1)),
  ).toEqual([{ kind: "reflect", cell: 0 }]);
  expect(
    publicBoardEffects(start, board([{ ...closed, state: "mine" }])),
  ).toEqual([{ kind: "explosion", cell: 0 }]);
  expect(
    publicBoardEffects(start, board([{ ...closed, flagged: true }])),
  ).toEqual([{ kind: "flag", cell: 0 }]);
  expect(
    publicBoardEffects(board([{ ...closed, flagged: true }]), start),
  ).toEqual([{ kind: "unflag", cell: 0 }]);
});
test("flood effects have a bounded count and never delay the public board update", () => {
  const cells = Array.from({ length: 256 }, (_, cell) => ({ ...closed, cell }));
  const effects = publicBoardEffects(
    board(cells),
    board(cells.map((cell) => ({ ...cell, state: "safe", number: 1 }))),
  );
  expect(effects.length).toBe(16);
});
