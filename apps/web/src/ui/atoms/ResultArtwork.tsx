import { art } from "../../board/art";

export function ResultArtwork({
  outcome,
  compact = false,
}: {
  outcome: "win" | "loss" | "draw" | "abort" | "cancelled";
  compact?: boolean;
}) {
  const name =
    outcome === "win"
      ? compact
        ? "mascot-happy"
        : "victory"
      : outcome === "loss"
        ? compact
          ? "mascot-sad"
          : "defeat"
        : "mascot-default";
  return (
    <div
      class={`result-art ${compact ? "result-art--compact" : ""}`}
      data-outcome={outcome}
      aria-hidden="true"
    >
      <img src={art(name)} alt="" />
    </div>
  );
}
