import type {
  AccountSummary,
  AdminErrorCode,
  CommandResult,
  ConsoleCommand,
} from "@liar/admin-protocol";
import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import {
  CommandKeys,
  confirms,
  MEMO_LIMIT,
  memoFits,
  memoLength,
  retypeTarget,
} from "../../services/sanctions";
import { Field } from "../atoms/Field";
import { useAdmin } from "../context";
import type { Fact } from "../molecules/Facts";
import type { FailureMessages } from "../useTask";
import { ConfirmDialog } from "./ConfirmDialog";

/** A refusal from the game server reads differently from one by the console itself. */
const MESSAGES: FailureMessages = {
  live_unavailable: "command.unknown",
  unavailable: "command.unavailable",
  forbidden: "command.forbidden",
};

export interface CommandDialogProps<Reason extends string> {
  title: string;
  caption: string;
  tone?: "default" | "danger";
  facts?: Fact[];
  warning?: string;
  confirm: string;
  reasons: readonly Reason[];
  reasonLabel: string;
  /** Where the reason names are: `action_reason` or `reversal_reason`. */
  reasonPrefix: string;
  /** Whether the command needs a passkey check from the last five minutes. */
  reauth: boolean;
  /** The account whose name is typed again before a measure without an end. */
  retype?: AccountSummary;
  /** False while the fields in `children` are incomplete. */
  complete?: boolean;
  command(reason: Reason): ConsoleCommand;
  onClose(): void;
  onFailed?(code: AdminErrorCode): void;
  onDone(result: CommandResult): void;
  children?: ComponentChildren;
}

/**
 * One command to the game server: a reason the player is told, a note only the audit log
 * keeps, and the retyped target when the measure has no end. The operator service checks all
 * of it again; this only keeps the button off until the form is complete.
 */
export function CommandDialog<Reason extends string>({
  reasons,
  reasonLabel,
  reasonPrefix,
  retype,
  complete = true,
  command,
  onDone,
  children,
  ...dialog
}: CommandDialogProps<Reason>) {
  const { services, t, label } = useAdmin();
  const [reason, setReason] = useState<Reason | "">("");
  const [memo, setMemo] = useState("");
  const [typed, setTyped] = useState("");
  const [keys] = useState(() => new CommandKeys());
  const length = memoLength(memo);
  const fits = memoFits(memo);
  const ready =
    complete && reason !== "" && fits && (!retype || confirms(typed, retype));

  async function send() {
    if (reason === "") return;
    const chosen = command(reason);
    const confirmation = retype ? typed : null;
    const outcome = await services.api.command({
      // The note is not part of the command, so changing it keeps the key.
      command_key: keys.key(JSON.stringify([chosen, confirmation])),
      command: chosen,
      memo: memo.trim() || null,
      confirmation,
    });
    onDone(outcome.result);
  }

  return (
    <ConfirmDialog
      {...dialog}
      ready={ready}
      messages={MESSAGES}
      onConfirm={send}
    >
      {children}
      <Field label={reasonLabel} hint={t("command.reason_hint")}>
        {(control) => (
          <select
            {...control}
            required
            value={reason}
            onChange={(event) => setReason(event.currentTarget.value as Reason)}
          >
            <option value="" disabled>
              {t("command.reason_choose")}
            </option>
            {reasons.map((code) => (
              <option key={code} value={code}>
                {label(reasonPrefix, code)} · {code}
              </option>
            ))}
          </select>
        )}
      </Field>
      <Field label={t("command.memo")} hint={t("command.memo_hint")}>
        {(control) => (
          <>
            <textarea
              {...control}
              rows={2}
              value={memo}
              aria-invalid={!fits}
              onInput={(event) => setMemo(event.currentTarget.value)}
            />
            <span
              class={`memo-count caption mono ${fits ? "" : "memo-count--over"}`}
              aria-live="polite"
            >
              {t("command.memo_count", { count: length, limit: MEMO_LIMIT })}
            </span>
          </>
        )}
      </Field>
      {retype && (
        <Field
          label={t("command.retype", { target: retypeTarget(retype) })}
          hint={t("command.retype_hint")}
        >
          {(control) => (
            <input
              {...control}
              autocomplete="off"
              spellcheck={false}
              value={typed}
              onInput={(event) => setTyped(event.currentTarget.value)}
            />
          )}
        </Field>
      )}
    </ConfirmDialog>
  );
}
