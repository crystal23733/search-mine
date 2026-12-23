import type { RoundResult } from "@liar/protocol";

/** Ends with no winner and no places, as the server decides them. */
const UNPLACED: ReadonlySet<RoundResult["reason"]> = new Set([
  "server_failure",
  "abandoned",
  "cancelled",
  "operator_void",
]);

export function roundOutcome(
  result: RoundResult,
  seat: number,
): "abort" | "win" | "draw" | "loss" {
  if (UNPLACED.has(result.reason)) return "abort";
  if (result.winner === seat) return "win";
  return result.winner === null ? "draw" : "loss";
}

/** The message key under the round's results. */
export function roundMessage(
  result: RoundResult,
): "match.result.abort" | `match.reason.${RoundResult["reason"]}` {
  return result.reason === "abandoned"
    ? "match.result.abort"
    : `match.reason.${result.reason}`;
}
