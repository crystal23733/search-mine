import { useState } from "preact/hooks";
import { PasskeyFailure } from "../services/passkeys";
import { useAdmin } from "./context";
import { failureCode } from "./useResource";

/** Runs one action at a time and turns its failure into a sentence. */
export function useTask() {
  const { t } = useAdmin();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  async function run(task: () => Promise<void>): Promise<unknown> {
    if (busy) return undefined;
    setBusy(true);
    setProblem("");
    try {
      await task();
      return undefined;
    } catch (error) {
      setProblem(
        error instanceof PasskeyFailure
          ? t(`passkey.${error.problem}`)
          : t(`error.${failureCode(error)}`),
      );
      return error;
    } finally {
      setBusy(false);
    }
  }
  return { busy, problem, setProblem, run };
}
