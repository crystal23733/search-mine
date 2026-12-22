import { useEffect, useState } from "preact/hooks";
import { useUi } from "./context";

export function useMotionAllowed() {
  const { preferences } = useUi();
  const [systemReduced, setSystemReduced] = useState(
    () =>
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false,
  );
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-reduced-motion: reduce)");
    if (!query) return;
    const update = () => setSystemReduced(query.matches);
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);
  return (
    preferences.motion !== "reduce" &&
    !systemReduced &&
    preferences.contrast !== "high"
  );
}
