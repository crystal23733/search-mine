import type {
  AccountSummary,
  AdminErrorCode,
  CommandResult,
  ConsoleCommand,
  SanctionDuration,
  SanctionKind,
  SanctionView,
} from "@liar/admin-protocol";
import { useId, useState } from "preact/hooks";
import { NO_VALUE } from "../services/format";
import type { MessageKey } from "../services/i18n";
import {
  ACTION_REASONS,
  confirms,
  DURATIONS,
  isPermanent,
  retypeTarget,
  REVERSAL_REASONS,
} from "../services/sanctions";
import { dateTime } from "../services/time";
import { Button } from "../ui/atoms/Button";
import { Icon } from "../ui/atoms/Icon";
import { useAdmin, useSession } from "../ui/context";
import { TableScroll } from "../ui/molecules/TableScroll";
import { CommandDialog, type Retype } from "../ui/organisms/CommandDialog";

export type IssueKind =
  "account_reset_nickname" | "account_exclude_ranking" | "account_suspend";
const KINDS: readonly { kind: IssueKind; sanction: SanctionKind }[] = [
  { kind: "account_reset_nickname", sanction: "nickname_reset" },
  { kind: "account_exclude_ranking", sanction: "ranking_exclusion" },
  { kind: "account_suspend", sanction: "play_suspension" },
];
const EFFECTS: Record<IssueKind, MessageKey[]> = {
  account_reset_nickname: ["measure.effect_reset_1", "measure.effect_reset_2"],
  account_exclude_ranking: [
    "measure.effect_exclude_1",
    "measure.effect_exclude_2",
  ],
  account_suspend: ["measure.effect_suspend_1", "measure.effect_suspend_2"],
};
const sanctionOf = (kind: IssueKind) =>
  KINDS.find((item) => item.kind === kind)!.sanction;

/** A measure without an end names its target again: the nickname, or the ID's end. */
export function accountRetype(
  account: Pick<AccountSummary, "id" | "nickname">,
  t: ReturnType<typeof useAdmin>["t"],
): Retype {
  return {
    label: t("command.retype", { target: retypeTarget(account) }),
    hint: t("command.retype_hint"),
    matches: (typed) => confirms(typed, account),
  };
}

export function displayName(account: AccountSummary): string {
  return account.nickname ?? retypeTarget(account);
}

interface Outcome {
  onClose(): void;
  onFailed(code: AdminErrorCode): void;
  onDone(result: CommandResult): void;
}

/** Who may take which measure: the same line the operator service and the game server draw. */
export function useMeasures() {
  const { permissions } = useSession();
  const timed = permissions.includes("issue_sanctions");
  const endless = timed && permissions.includes("issue_permanent_sanctions");
  return {
    timed,
    endless,
    canLift: (sanction: SanctionView) =>
      sanction.state === "active" &&
      sanction.kind !== "nickname_reset" &&
      (isPermanent(sanction) ? endless : timed),
  };
}

export function IssueDialog({
  account,
  kind: initialKind,
  duration: initialDuration,
  ...outcome
}: {
  account: AccountSummary;
  kind: IssueKind;
  duration: SanctionDuration;
} & Outcome) {
  const { t, label } = useAdmin();
  const { endless } = useMeasures();
  const [kind, setKind] = useState(initialKind);
  const [duration, setDuration] = useState(initialDuration);
  const name = displayName(account);
  const timed = kind !== "account_reset_nickname";
  const permanent = timed && duration === "permanent";
  const kindName = label("sanction_kind", sanctionOf(kind));
  const kindsId = useId();
  const durationsId = useId();

  function command(reason: (typeof ACTION_REASONS)[number]): ConsoleCommand {
    if (kind === "account_reset_nickname")
      return { kind, account_id: account.id, reason };
    return { kind, account_id: account.id, duration, reason };
  }

  return (
    <CommandDialog
      {...outcome}
      tone={permanent ? "danger" : "default"}
      title={
        permanent
          ? t("measure.permanent_title", { name, kind: kindName })
          : t("measure.title", { name })
      }
      caption={t(permanent ? "measure.permanent_caption" : "measure.caption")}
      facts={[
        [t("measure.target"), name],
        [t("player.id"), <span class="mono">{account.id}</span>],
        ...(permanent
          ? ([[t("measure.kind"), `${kindName} · ${t("measure.no_end")}`]] as [
              string,
              string,
            ][])
          : []),
      ]}
      warning={permanent ? t("measure.permanent_warning") : undefined}
      confirm={
        !timed
          ? t("measure.apply_reset")
          : permanent
            ? t("measure.apply_permanent", { kind: kindName })
            : t("measure.apply_timed", {
                days: Number.parseInt(duration, 10),
                kind: kindName,
              })
      }
      reasons={ACTION_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="action_reason"
      reauth={permanent}
      retype={permanent ? accountRetype(account, t) : undefined}
      command={command}
    >
      <fieldset class="choice-group" aria-labelledby={kindsId}>
        <legend id={kindsId}>{t("measure.kind")}</legend>
        <div class="choice-cards">
          {KINDS.map((item) => (
            <label key={item.kind} class="choice-card">
              <input
                type="radio"
                name="measure-kind"
                checked={kind === item.kind}
                onChange={() => setKind(item.kind)}
              />
              <span>{label("sanction_kind", item.sanction)}</span>
            </label>
          ))}
        </div>
      </fieldset>
      {timed && (
        <fieldset class="choice-group" aria-labelledby={durationsId}>
          <legend id={durationsId}>{t("measure.duration")}</legend>
          <div class="choice-chips">
            {DURATIONS.map((value) => {
              const locked = value === "permanent" && !endless;
              return (
                <label
                  key={value}
                  class={`choice-chip ${value === "permanent" ? "choice-chip--danger" : ""}`}
                >
                  <input
                    type="radio"
                    name="measure-duration"
                    checked={duration === value}
                    disabled={locked}
                    onChange={() => setDuration(value)}
                  />
                  <span>{label("duration", value)}</span>
                  {value === "permanent" && (
                    <span class="badge badge--owner">
                      {locked && <Icon name="lock" size={12} />}
                      {t("measure.owner_only")}
                    </span>
                  )}
                </label>
              );
            })}
          </div>
        </fieldset>
      )}
      <section class="effects" aria-label={t("measure.effects")}>
        <strong>{t("measure.effects")}</strong>
        <ul>
          {EFFECTS[kind].map((effect) => (
            <li key={effect}>
              <Icon name="check" size={14} />
              {t(effect)}
            </li>
          ))}
        </ul>
      </section>
    </CommandDialog>
  );
}

export function LiftDialog({
  sanction,
  ...outcome
}: { sanction: SanctionView } & Outcome) {
  const { t, label, locale } = useAdmin();
  const kind = label("sanction_kind", sanction.kind);
  return (
    <CommandDialog
      {...outcome}
      title={t("lift.title", { kind })}
      caption={t("lift.caption")}
      facts={[
        [t("measure.kind"), kind],
        [t("command.reason"), label("action_reason", sanction.reason)],
        [t("measure.period"), <Period sanction={sanction} locale={locale} />],
      ]}
      confirm={t("lift.action")}
      reasons={REVERSAL_REASONS}
      reasonLabel={t("lift.reason")}
      reasonPrefix="reversal_reason"
      reauth={isPermanent(sanction)}
      command={(reason) => ({
        kind: "sanction_lift",
        sanction_id: sanction.id,
        reason,
      })}
    />
  );
}

function Period({
  sanction,
  locale,
}: {
  sanction: SanctionView;
  locale: ReturnType<typeof useAdmin>["locale"];
}) {
  const { t } = useAdmin();
  const start = dateTime(sanction.starts_at, locale);
  if (sanction.kind === "nickname_reset")
    return <span class="mono">{start}</span>;
  return (
    <>
      <span class="mono cell-line">{start}</span>
      <span class="mono cell-line">
        ~{" "}
        {sanction.ends_at === null
          ? t("measure.no_end")
          : dateTime(sanction.ends_at, locale)}
      </span>
    </>
  );
}

/** The measures in force now; a nickname reset is done once applied. */
export function ActiveMeasures({ sanctions }: { sanctions: SanctionView[] }) {
  const { t, locale } = useAdmin();
  const active = sanctions.filter(
    (sanction) =>
      sanction.state === "active" && sanction.kind !== "nickname_reset",
  );
  if (active.length === 0)
    return (
      <p class="measure-badges">
        <span class="badge badge--plain">{t("measure.none")}</span>
      </p>
    );
  return (
    <p class="measure-badges">
      {active.map((sanction) => (
        <span key={sanction.id} class="measure-badge">
          <span class="badge badge--danger">
            {t(`measure.active_${sanction.kind}` as MessageKey)}
          </span>
          <span class="caption mono">
            {sanction.ends_at === null
              ? t("measure.no_end")
              : t("measure.until", {
                  time: dateTime(sanction.ends_at, locale),
                })}
          </span>
        </span>
      ))}
    </p>
  );
}

export function MeasureHistory({
  sanctions,
  onLift,
}: {
  sanctions: SanctionView[];
  onLift(sanction: SanctionView): void;
}) {
  const { t, label, locale } = useAdmin();
  const { canLift } = useMeasures();
  if (sanctions.length === 0)
    return <p class="resource-state caption">{t("measure.no_history")}</p>;
  return (
    <TableScroll label={t("measure.history")}>
      <thead>
        <tr>
          <th scope="col">{t("measure.kind")}</th>
          <th scope="col">{t("command.reason")}</th>
          <th scope="col">{t("measure.period")}</th>
          <th scope="col">{t("measure.state")}</th>
          <th scope="col">{t("measure.issued_by")}</th>
          <th scope="col">
            <span class="visually-hidden">{t("measure.actions")}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        {sanctions.map((sanction) => {
          const kind = label("sanction_kind", sanction.kind);
          return (
            <tr key={sanction.id}>
              <th scope="row" class="nowrap">
                {kind}
              </th>
              <td>
                <span class="cell-line">
                  {label("action_reason", sanction.reason)}
                </span>
                <span class="caption mono cell-line">{sanction.reason}</span>
              </td>
              <td>
                <Period sanction={sanction} locale={locale} />
              </td>
              <td>
                <span class={`measure-state measure-state--${sanction.state}`}>
                  {label("sanction_state", sanction.state)}
                </span>
                {sanction.lift_reason && (
                  <span class="caption">
                    {" · "}
                    {label("reversal_reason", sanction.lift_reason)}
                  </span>
                )}
                {sanction.lifted_at !== null && (
                  <span class="caption mono cell-line">
                    {dateTime(sanction.lifted_at, locale)}
                  </span>
                )}
              </td>
              <td>
                <span class="cell-line">{sanction.issued_by ?? NO_VALUE}</span>
                {sanction.lifted_by && (
                  <span class="caption cell-line">
                    {t("measure.lifted_by", { name: sanction.lifted_by })}
                  </span>
                )}
              </td>
              <td>
                {canLift(sanction) && (
                  <Button
                    variant="text"
                    aria-label={t("lift.label", { kind })}
                    onClick={() => onLift(sanction)}
                  >
                    {t("lift.action")}
                  </Button>
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </TableScroll>
  );
}
