import type { ComponentChildren } from "preact";
import type { PersonalResult as StoredResult } from "@liar/protocol";
import { useUi } from "../context";
import { Card } from "../atoms/Card";
import { ResultArtwork } from "../atoms/ResultArtwork";
import { Button } from "../atoms/Button";
import { NavLink } from "../molecules/NavLink";
import { numberFormat } from "../../services/number-format";
export function PersonalResult({
  result,
  ownName,
  onAgain,
  againLabel,
  historyLink = true,
  report,
}: {
  result: StoredResult;
  ownName: string;
  onAgain(): void;
  againLabel?: string;
  historyLink?: boolean;
  /** Reporting the opponent of the match this result belongs to. */
  report?: ComponentChildren;
}) {
  const { t, locale } = useUi();
  const number = (value: number) => numberFormat(locale).format(value);
  return (
    <section class="online-result" data-testid="personal-result">
      <ResultArtwork outcome={result.result.outcome} />
      <p class="eyebrow">{t("result.savedTitle")}</p>
      <h2 aria-live="polite">{t(`match.result.${result.result.outcome}`)}</h2>
      <p>{t(`match.reason.${result.result.reason}`)}</p>
      <Card>
        <h3>{ownName}</h3>
        {result.own === null ? (
          <p>{t("result.statsUnavailable")}</p>
        ) : (
          <>
            <p>
              {t("result.openedSafe", {
                count: number(result.own.opened_safe),
              })}
            </p>
            <p>{t("match.mistakes", { count: number(result.own.mistakes) })}</p>
            <p>
              {t("match.accusations", {
                correct: number(result.own.correct_accusations),
                total: number(result.own.accusation_attempts),
              })}
            </p>
          </>
        )}
        <output data-testid="recording">{t("queue.recording.saved")}</output>
      </Card>
      <div class="result-actions">
        {historyLink && (
          <NavLink path="/me/history" class="button">
            {t("me.history")}
          </NavLink>
        )}
        <Button variant="primary" onClick={onAgain}>
          {againLabel ?? t("queue.again")}
        </Button>
        <NavLink path="/" class="button">
          {t("home")}
        </NavLink>
      </div>
      {report && <div class="result-report">{report}</div>}
    </section>
  );
}
