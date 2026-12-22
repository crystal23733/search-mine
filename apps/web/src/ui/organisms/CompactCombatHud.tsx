import type { GameView } from "@liar/protocol";
import { useUi } from "../context";

// The full accessible summaries remain available below the board on mobile.
export function CompactCombatHud({
  view,
  opponents,
  remainingMs = view.remaining_ms,
}: {
  view: Pick<GameView, "own" | "rules" | "remaining_ms">;
  opponents: readonly (number | null)[];
  remainingMs?: number;
}) {
  const { t } = useUi();
  const { width, height, mines, gauge_capacity } = view.rules.rules;
  const total = width * height - mines;
  const opened = view.own.cells.filter((cell) => cell.state === "safe").length;
  const seconds = Math.ceil(Math.max(0, remainingMs) / 1000);
  const time = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
  return (
    <div class="compact-combat-hud" aria-hidden="true">
      <span class="combat-time">{time}</span>
      <span class="combat-count">
        {t("match.you")}{" "}
        <strong>
          {opened}/{total}
        </strong>
      </span>
      <span class="combat-count">
        {t("match.gauge")}{" "}
        <strong>
          {view.own.gauge}/{gauge_capacity}
        </strong>
      </span>
      <span class="combat-opponents">
        {t("rooms.opponents")}{" "}
        {opponents.map((value, index) => (
          <strong key={index}>
            {value === null ? t("rooms.dnf") : `${value}/${total}`}
          </strong>
        ))}
      </span>
    </div>
  );
}
