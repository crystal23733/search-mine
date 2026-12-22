import { useEffect, useRef, useState } from "preact/hooks";
import type { OwnBoard } from "@liar/protocol";
import { publicBoardEffects, type CellEffect } from "../../board/effects";
import { useMotionAllowed } from "../useMotionAllowed";

export function BoardEffects({
  own,
  width,
  pitch,
  active,
}: {
  own: OwnBoard;
  width: number;
  pitch: number;
  active: boolean;
}) {
  const motion = useMotionAllowed();
  const previous = useRef<OwnBoard | undefined>(undefined);
  const serial = useRef(0);
  const timeout = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [effects, setEffects] = useState<{ id: number; items: CellEffect[] }>();
  useEffect(() => {
    const before = previous.current;
    previous.current = active ? own : undefined;
    if (!active || !motion) {
      clearTimeout(timeout.current);
      setEffects(undefined);
      return;
    }
    const items = publicBoardEffects(before, own);
    if (!items.length) return;
    clearTimeout(timeout.current);
    setEffects({ id: ++serial.current, items });
    timeout.current = setTimeout(() => setEffects(undefined), 480);
  }, [own, active, motion]);
  useEffect(() => () => clearTimeout(timeout.current), []);
  if (!motion || !active || !effects) return null;
  return (
    <div class="board-effects" aria-hidden="true">
      {effects.items.map(({ kind, cell }) => (
        <span
          key={`${effects.id}:${cell}`}
          class={`cell-effect cell-effect--${kind}`}
          data-effect={kind}
          style={{
            left: ((cell % width) + 0.5) * pitch,
            top: (Math.floor(cell / width) + 0.5) * pitch,
            width: pitch,
            height: pitch,
          }}
        />
      ))}
    </div>
  );
}
