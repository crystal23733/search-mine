import { useState } from "preact/hooks";
import { BOARD_TEXTURES } from "../../board/art";

export function BoardSymbol({
  kind,
  fallback,
}: {
  kind: "flag" | "mine";
  fallback: string;
}) {
  const [loaded, setLoaded] = useState(false);
  return (
    <span class="board-symbol" data-loaded={loaded} aria-hidden="true">
      <span class="symbol-fallback">{fallback}</span>
      <img
        src={BOARD_TEXTURES[kind]}
        alt=""
        onLoad={() => setLoaded(true)}
        onError={() => setLoaded(false)}
      />
    </span>
  );
}
