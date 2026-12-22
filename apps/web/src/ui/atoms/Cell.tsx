/* oxlint-disable jsx-a11y/no-redundant-roles -- Explicit gridcell preserves the interactive role across DOM accessibility consumers that otherwise expose td as cell. */
import type { JSX } from "preact";
import type { PublicCell } from "@liar/protocol";
import { cellText } from "../../board/presentation";
import { BoardSymbol } from "./BoardSymbol";
export function Cell({
  cell,
  label,
  selected,
  locked,
  hint,
  ...events
}: {
  cell: PublicCell;
  label: string;
  selected: boolean;
  locked: boolean;
  hint?: string;
} & Pick<
  JSX.IntrinsicElements["td"],
  "onClick" | "onKeyDown" | "onContextMenu" | "onFocus" | "ref"
>) {
  return (
    <td
      {...events}
      role="gridcell"
      data-cell={cell.cell}
      data-state={cell.state}
      data-number={cell.state === "safe" ? (cell.number ?? "") : ""}
      data-hint={hint}
      class="board-cell"
      aria-label={label}
      aria-selected={selected}
      aria-current={hint ? "step" : undefined}
      aria-disabled={locked}
      tabIndex={selected ? 0 : -1}
    >
      {cell.flagged || cell.state === "mine" ? (
        <BoardSymbol
          key={cell.flagged ? "flag" : "mine"}
          kind={cell.flagged ? "flag" : "mine"}
          fallback={cellText(cell)}
        />
      ) : (
        <span aria-hidden="true">{cellText(cell)}</span>
      )}
    </td>
  );
}
