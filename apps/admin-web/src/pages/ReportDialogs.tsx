import type {
  ActionReason,
  AdminErrorCode,
  CommandResult,
  DismissReason,
  ReportView,
  SanctionDuration,
} from "@liar/admin-protocol";
import { useId, useState } from "preact/hooks";
import {
  DISMISS_REASONS,
  measureCommand,
  measuresFor,
  resolution,
  usualMeasure,
  type ReportMeasure,
} from "../services/reports";
import { NO_VALUE } from "../services/format";
import { ACTION_REASONS, DURATIONS } from "../services/sanctions";
import { Icon } from "../ui/atoms/Icon";
import { useAdmin } from "../ui/context";
import { type Fact } from "../ui/molecules/Facts";
import { CommandDialog } from "../ui/organisms/CommandDialog";
import { accountRetype, useMeasures } from "./PlayerMeasures";

export interface ReportOutcome {
  onClose(): void;
  onFailed(code: AdminErrorCode): void;
  /** `resolved` is false when a measure failed and the report was left open. */
  onDone(result: CommandResult, resolved: boolean): void;
}

/** The target as the queue shows it: the current name, or that it has none. */
export function targetName(
  report: ReportView,
  t: ReturnType<typeof useAdmin>["t"],
): string {
  return report.target_nickname ?? t("seat.unnamed");
}

function useFacts(report: ReportView): Fact[] {
  const { t, label } = useAdmin();
  return [
    [t("report.target"), targetName(report, t)],
    [t("player.id"), <span class="mono">{report.target_id}</span>],
    [t("report.reason"), label("action_reason", report.reason)],
    [t("report.text"), report.reported_text ?? NO_VALUE],
  ];
}

export function DismissDialog({
  report,
  onDone,
  ...outcome
}: { report: ReportView } & ReportOutcome) {
  const { t } = useAdmin();
  const shown = useFacts(report);
  const name = targetName(report, t);
  return (
    <CommandDialog<DismissReason>
      {...outcome}
      onDone={(result) => onDone(result, true)}
      title={t("report.dismiss_title", { name })}
      caption={t("report.dismiss_caption")}
      facts={shown}
      confirm={t("report.dismiss")}
      reasons={DISMISS_REASONS}
      reasonLabel={t("report.dismiss_reason")}
      reasonShown={false}
      reasonPrefix="dismiss_reason"
      reauth={false}
      command={(reason) => ({
        kind: "report_resolve",
        report_id: report.id,
        resolution: { outcome: "dismissed", reason },
      })}
    />
  );
}

/**
 * Takes one measure and closes the report with it: the measure goes first with its own key,
 * and the report is resolved only once the measure took effect.
 */
export function ActionDialog({
  report,
  onDone,
  ...outcome
}: { report: ReportView } & ReportOutcome) {
  const { t, label } = useAdmin();
  const shown = useFacts(report);
  const { endless } = useMeasures();
  const [measure, setMeasure] = useState<ReportMeasure>(() =>
    usualMeasure(report),
  );
  const [duration, setDuration] = useState<SanctionDuration>("7d");
  const timed =
    measure === "account_suspend" || measure === "account_exclude_ranking";
  const permanent = timed && duration === "permanent";
  const name = targetName(report, t);
  const measuresId = useId();
  const durationsId = useId();
  const target = { id: report.target_id, nickname: report.target_nickname };

  return (
    <CommandDialog<ActionReason>
      {...outcome}
      onDone={(result, followed) =>
        onDone(result, measure === "none" || followed)
      }
      tone={permanent ? "danger" : "default"}
      title={t("report.action_title", { name })}
      caption={t("report.action_caption")}
      facts={shown}
      warning={permanent ? t("measure.permanent_warning") : undefined}
      confirm={t(measure === "none" ? "report.resolve" : "report.act")}
      reasons={ACTION_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="action_reason"
      reasonShown={timed || measure === "account_reset_nickname"}
      initialReason={report.reason}
      reauth={permanent}
      retype={permanent ? accountRetype(target, t) : undefined}
      command={(reason) =>
        measureCommand(report, measure, reason, duration) ??
        resolution(report, "none", reason)!
      }
      followUp={
        measure === "none"
          ? undefined
          : (reason, first) => resolution(report, measure, reason, first)
      }
    >
      <fieldset class="choice-group" aria-labelledby={measuresId}>
        <legend id={measuresId}>{t("report.measure")}</legend>
        <div class="choice-cards">
          {measuresFor(report).map((item) => (
            <label key={item} class="choice-card">
              <input
                type="radio"
                name="report-measure"
                checked={measure === item}
                onChange={() => setMeasure(item)}
              />
              <span>{t(`report.measure_${item}`)}</span>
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
                    name="report-duration"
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
    </CommandDialog>
  );
}
