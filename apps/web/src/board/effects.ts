import type { OwnBoard } from "@liar/protocol";

export type CellEffect = {
  kind: "open" | "flag" | "unflag" | "explosion" | "reflect";
  cell: number;
};

// Only observed transitions are eligible. A normal number first appearing never
// carries any indication of whether it was manipulated by the opponent.
export function publicBoardEffects(
  previous: OwnBoard | undefined,
  next: OwnBoard,
): CellEffect[] {
  if (!previous || previous.cells.length !== next.cells.length) return [];
  const before = new Map(previous.cells.map((cell) => [cell.cell, cell]));
  const important: CellEffect[] = [],
    ordinary: CellEffect[] = [];
  const corrected =
    next.stats.correct_accusations > previous.stats.correct_accusations;
  for (const cell of next.cells) {
    const last = before.get(cell.cell);
    if (!last) continue;
    if (last.state === "closed" && cell.state === "mine")
      important.push({ kind: "explosion", cell: cell.cell });
    else if (
      corrected &&
      last.state === "safe" &&
      cell.state === "safe" &&
      last.number !== cell.number
    )
      important.push({ kind: "reflect", cell: cell.cell });
    else if (last.state === "closed" && cell.state === "safe")
      ordinary.push({ kind: "open", cell: cell.cell });
    else if (last.flagged !== cell.flagged)
      ordinary.push({
        kind: cell.flagged ? "flag" : "unflag",
        cell: cell.cell,
      });
  }
  return [...important, ...ordinary].slice(0, 16);
}
