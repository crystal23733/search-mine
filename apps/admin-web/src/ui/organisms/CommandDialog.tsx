import type {
  AdminErrorCode,
  CommandOutcome,
  CommandResult,
  ConsoleCommand,
} from "@liar/admin-protocol";
import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import {
  CommandKeys,
  MEMO_LIMIT,
  memoFits,
  memoLength,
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

/** The target typed again before the command can be sent, as the operator service checks it. */
export interface Retype {
  label: string;
  hint: string;
  matches(typed: string): boolean;
}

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
  /** False when players are never told the reason, as for a room or a match. */
  reasonShown?: boolean;
  /** Whether the command needs a passkey check from the last five minutes. */
  reauth: boolean;
  retype?: Retype;
  /** The reason chosen when the dialog opens. */
  initialReason?: Reason;
  /** False while the fields in `children` are incomplete. */
  complete?: boolean;
  command(reason: Reason): ConsoleCommand;
  /**
   * A second command sent once the first is answered, with its own key; null sends none.
   * Pressing the button again resends both keys, so neither is applied twice.
   */
  followUp?(reason: Reason, first: CommandOutcome): ConsoleCommand | null;
  onClose(): void;
  onFailed?(code: AdminErrorCode): void;
  /** `followed` when the follow-up was sent and `result` is its answer. */
  onDone(result: CommandResult, followed: boolean): void;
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
  reasonShown = true,
  reasonPrefix,
  retype,
  initialReason,
  complete = true,
  command,
  followUp,
  onDone,
  children,
  ...dialog
}: CommandDialogProps<Reason>) {
  const { services, t, label } = useAdmin();
  const [reason, setReason] = useState<Reason | "">(initialReason ?? "");
  const [memo, setMemo] = useState("");
  const [typed, setTyped] = useState("");
  const [keys] = useState(() => new CommandKeys());
  const [followKeys] = useState(() => new CommandKeys());
  const length = memoLength(memo);
  const fits = memoFits(memo);
  const ready =
    complete && reason !== "" && fits && (!retype || retype.matches(typed));

  async function send() {
    if (reason === "") return;
    const chosen = command(reason);
    const confirmation = retype ? typed : null;
    const note = memo.trim() || null;
    const outcome = await services.api.command({
      // The note is not part of the command, so changing it keeps the key.
      command_key: keys.key(JSON.stringify([chosen, confirmation])),
      command: chosen,
      memo: note,
      confirmation,
    });
    const next = followUp?.(reason, outcome) ?? null;
    if (!next) return onDone(outcome.result, false);
    const followed = await services.api.command({
      command_key: followKeys.key(JSON.stringify(next)),
      command: next,
      memo: note,
      confirmation: null,
    });
    onDone(followed.result, true);
  }

  return (
    <ConfirmDialog
      {...dialog}
      ready={ready}
      messages={MESSAGES}
      onConfirm={send}
    >
      {children}
      <Field
        label={reasonLabel}
        hint={t(reasonShown ? "command.reason_hint" : "command.reason_hidden")}
      >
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
        <Field label={retype.label} hint={retype.hint}>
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
