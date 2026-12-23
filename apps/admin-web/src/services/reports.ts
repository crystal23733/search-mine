import type {
  ActionReason,
  CommandOutcome,
  ConsoleCommand,
  DismissReason,
  ReportView,
  SanctionDuration,
  VoidReason,
} from "@liar/admin-protocol";

export type ReportFilter = "open" | "actioned" | "dismissed" | "all";
export const REPORT_FILTERS: readonly ReportFilter[] = [
  "open",
  "actioned",
  "dismissed",
  "all",
];
export const DISMISS_REASONS: readonly DismissReason[] = [
  "no_violation",
  "insufficient_evidence",
];
export const VOID_REASONS: readonly VoidReason[] = [
  "cheating_suspected",
  "abusive_play",
  "stuck_match",
];
/** An open report this old is close to the 48 hours it should wait at most. */
export const OVERDUE_HOURS = 40;

export function hoursWaited(report: ReportView, now: number): number {
  return Math.max(0, Math.floor((now - report.created_at) / 3_600));
}

/** What a report can be closed with; `none` links no new measure. */
export type ReportMeasure =
  | "account_reset_nickname"
  | "account_suspend"
  | "account_exclude_ranking"
  | "room_reset_name"
  | "room_close"
  | "none";
const SANCTIONS: readonly ReportMeasure[] = [
  "account_reset_nickname",
  "account_suspend",
  "account_exclude_ranking",
];

/** Room measures act on the room the report was made in, so only a room report has them. */
export function measuresFor(report: ReportView): ReportMeasure[] {
  return [
    ...SANCTIONS,
    ...(report.context_kind === "room"
      ? (["room_reset_name", "room_close"] as const)
      : []),
    "none",
  ];
}
/** The measure that usually fits the report's reason. */
export function usualMeasure(report: ReportView): ReportMeasure {
  if (report.reason === "offensive_nickname") return "account_reset_nickname";
  if (report.reason === "offensive_room_name" && report.context_kind === "room")
    return "room_reset_name";
  return "account_suspend";
}

/** The command that takes the measure, or null for none. */
export function measureCommand(
  report: ReportView,
  measure: ReportMeasure,
  reason: ActionReason,
  duration: SanctionDuration,
): ConsoleCommand | null {
  const account_id = report.target_id;
  const room_id = report.context_id;
  switch (measure) {
    case "account_reset_nickname":
      return { kind: measure, account_id, reason };
    case "account_suspend":
    case "account_exclude_ranking":
      return { kind: measure, account_id, duration, reason };
    case "room_reset_name":
    case "room_close":
      return { kind: measure, room_id, reason };
    case "none":
      return null;
  }
}

/**
 * Closes the report once its measure took effect, linking the sanction only when the measure
 * made one. Null after a measure that was not applied: the report then stays open.
 */
export function resolution(
  report: ReportView,
  measure: ReportMeasure,
  reason: ActionReason,
  measured?: CommandOutcome,
): ConsoleCommand | null {
  if (
    measured &&
    measured.result !== "applied" &&
    measured.result !== "unchanged"
  )
    return null;
  const made =
    measured?.result === "applied" && SANCTIONS.includes(measure)
      ? measured.result_ref
      : null;
  return {
    kind: "report_resolve",
    report_id: report.id,
    resolution: { outcome: "actioned", reason, sanction_id: made },
  };
}

/** The same comparison the operator service makes for a void; it decides. */
export function tailMatches(typed: string, id: string): boolean {
  return (
    typed.length <= 64 &&
    typed.trim().toLowerCase() === id.slice(-6).toLowerCase()
  );
}
