import { useEffect, useRef, useState } from "preact/hooks";
import { useMotionAllowed } from "../useMotionAllowed";

export function AttackEffect({ confirmed }: { confirmed?: string | number }) {
  const motion = useMotionAllowed();
  const previous = useRef(confirmed);
  const [effect, setEffect] = useState<string | number>();
  useEffect(() => {
    const before = previous.current;
    previous.current = confirmed;
    if (!motion || confirmed === undefined) {
      setEffect(undefined);
      return;
    }
    if (confirmed === before) return;
    setEffect(confirmed);
    const timer = setTimeout(() => setEffect(undefined), 420);
    return () => clearTimeout(timer);
  }, [confirmed, motion]);
  return motion && effect !== undefined ? (
    <span
      key={effect}
      class="attack-effect"
      aria-hidden="true"
      data-effect="attack"
    />
  ) : null;
}
