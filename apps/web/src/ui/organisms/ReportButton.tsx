import type { AccountRestriction, RestrictionReason } from "@liar/protocol";
import { useEffect, useId, useRef, useState } from "preact/hooks";
import { AuthError } from "../../services/auth/types";
import {
  reportBlock,
  type ReportSubject,
} from "../../services/reports/subjects";
import { ReportFailure } from "../../services/reports/types";
import { restrictionOf } from "../../services/restriction";
import { Button } from "../atoms/Button";
import { Dialog } from "../atoms/Dialog";
import { useUi } from "../context";
import { useServiceStatus } from "../useServiceStatus";
import { useSnapshot } from "../useSnapshot";
import { RestrictionNotice } from "./RestrictionNotice";

type Refusal =
  | "reports.error.not_found"
  | "reports.error.report_limit"
  | "reports.error.rate_limited"
  | "reports.error.unavailable"
  | "reports.error.signIn";

function refusal(error: unknown): Refusal {
  if (error instanceof AuthError) return "reports.error.signIn";
  if (!(error instanceof ReportFailure)) return "reports.error.unavailable";
  switch (error.code) {
    case "not_found":
      return "reports.error.not_found";
    case "report_limit":
      return "reports.error.report_limit";
    case "rate_limited":
      return "reports.error.rate_limited";
    case "unauthorized":
      return "reports.error.signIn";
    default:
      return "reports.error.unavailable";
  }
}

/**
 * One player's report button and its dialog. It never says what happened to the report,
 * and a refusal never tells whether the player or the match exists.
 */
export function ReportButton({
  subject,
  name,
  round = false,
}: {
  subject: ReportSubject;
  /** How the screen names this player. */
  name: string;
  /** The button sits in a round's standings, next to the room's own list. */
  round?: boolean;
}) {
  const { t, services } = useUi();
  const auth = useSnapshot(services.auth);
  const online = useSnapshot(services.offline).online;
  const status = useServiceStatus().state;
  const noteId = useId();
  const radioName = useId();
  const [open, setOpen] = useState(false);
  const [reason, setReason] = useState<RestrictionReason | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<Refusal | null>(null);
  const [restriction, setRestriction] = useState<AccountRestriction | null>(
    null,
  );
  // A repeat is the same report to the server, so leaving the screen may forget it.
  const [done, setDone] = useState(false);
  const request = useRef<AbortController | null>(null);
  useEffect(() => () => request.current?.abort(), []);
  const port = services.reports;
  const block = reportBlock({
    available: Boolean(port),
    enabled: status.value?.features.player_reports === true,
    signedIn: Boolean(auth.account?.nickname) && services.auth.connected(),
    online,
  });
  const label = t(round ? "reports.openRound" : "reports.open", { name });

  function close() {
    request.current?.abort();
    request.current = null;
    setWorking(false);
    setOpen(false);
  }
  async function submit(event: Event) {
    event.preventDefault();
    const account = services.auth.read().account;
    if (!port || !reason || !account || working) return;
    const controller = new AbortController();
    request.current = controller;
    setWorking(true);
    setError(null);
    setRestriction(null);
    try {
      await port.send(
        { accountId: account.id, revision: services.auth.revision() },
        subject.context,
        reason,
        controller.signal,
      );
      if (controller.signal.aborted) return;
      setDone(true);
      setOpen(false);
    } catch (failure) {
      if (controller.signal.aborted) return;
      const restricted = restrictionOf(failure);
      if (restricted) setRestriction(restricted);
      else setError(refusal(failure));
    } finally {
      if (request.current === controller) request.current = null;
      setWorking(false);
    }
  }

  return (
    <span class="report-control">
      <Button
        variant="ghost"
        aria-label={done ? t("reports.sentLabel", { name }) : label}
        disabled={block !== null}
        aria-disabled={done ? "true" : undefined}
        aria-describedby={block ? noteId : undefined}
        onClick={() => {
          if (done || block) return;
          setReason(null);
          setError(null);
          setRestriction(null);
          setOpen(true);
        }}
      >
        {t(done ? "reports.sent" : "reports.button")}
      </Button>
      {block && (
        <span id={noteId} class="report-note">
          {t(`reports.blocked.${block}`)}
        </span>
      )}
      {done && <output class="report-note">{t("reports.accepted")}</output>}
      <Dialog open={open} onClose={close} title={label}>
        <form class="report-form" onSubmit={(event) => void submit(event)}>
          <fieldset class="report-reasons" disabled={working}>
            <legend>{t("reports.reason")}</legend>
            {subject.reasons.map((value) => (
              <label key={value} class="report-reason">
                <input
                  type="radio"
                  name={radioName}
                  value={value}
                  checked={reason === value}
                  onChange={() => setReason(value)}
                />
                {t(`restriction.reason.${value}`)}
              </label>
            ))}
          </fieldset>
          <p class="report-note">{t("reports.privacy")}</p>
          {restriction ? (
            <RestrictionNotice restriction={restriction} />
          ) : (
            error && <p role="alert">{t(error)}</p>
          )}
          <Button type="submit" variant="primary" disabled={!reason || working}>
            {t("reports.submit")}
          </Button>
        </form>
      </Dialog>
    </span>
  );
}
