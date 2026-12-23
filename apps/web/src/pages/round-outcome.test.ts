// @vitest-environment node
import { expect, test } from "vitest";
import type { RoundResult } from "@liar/protocol";
import { decodeRoundResult } from "../services/rooms/decode";
import { roundMessage, roundOutcome } from "./round-outcome";

const standings = [0, 1, 2].map((seat) => ({
  seat,
  nickname: `Player ${seat}`,
  rank: null,
  opened_safe: 10,
  forfeited: false,
}));

test("a voided round decodes and shows every seat an aborted round with the operator's reason", () => {
  const voided: RoundResult = {
    reason: "operator_void",
    winner: null,
    standings,
  };
  expect(decodeRoundResult(voided)).toEqual(voided);
  for (const seat of [0, 1, 2])
    expect(roundOutcome(voided, seat)).toBe("abort");
  expect(roundMessage(voided)).toBe("match.reason.operator_void");
  const won: RoundResult = {
    reason: "clear",
    winner: 1,
    standings: standings.map((entry) => ({
      ...entry,
      rank: entry.seat === 1 ? 1 : 2,
    })),
  };
  expect([0, 1].map((seat) => roundOutcome(won, seat))).toEqual([
    "loss",
    "win",
  ]);
  expect(roundOutcome({ ...won, winner: null }, 0)).toBe("draw");
  for (const reason of ["server_failure", "abandoned", "cancelled"] as const)
    expect(roundOutcome({ ...voided, reason }, 0)).toBe("abort");
  expect(roundMessage({ ...voided, reason: "abandoned" })).toBe(
    "match.result.abort",
  );
});
