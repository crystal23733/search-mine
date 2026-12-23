import type {
  AccountMatch,
  CommandResult,
  SanctionDuration,
  SanctionView,
} from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { matchPath } from "../routes";
import { count, NO_VALUE } from "../services/format";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { MatchId } from "../ui/atoms/MatchId";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin } from "../ui/context";
import { Facts } from "../ui/molecules/Facts";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { Tile } from "../ui/molecules/Tile";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";
import {
  ActiveMeasures,
  IssueDialog,
  LiftDialog,
  MeasureHistory,
  useMeasures,
  type IssueKind,
} from "./PlayerMeasures";

type Translate = ReturnType<typeof useAdmin>["t"];

export function modeText(
  mode: AccountMatch["mode"],
  participants: number,
  withBot: boolean,
  t: Translate,
): string {
  const base =
    mode === "duel" ? t("mode.duel") : t("mode.room", { count: participants });
  return withBot ? t("mode.with_bot", { mode: base }) : base;
}

export function rankText(
  rank: number | null,
  tied: boolean,
  t: Translate,
): string {
  if (rank === null) return NO_VALUE;
  return tied ? t("result.tied", { rank }) : String(rank);
}

export function outcomeText(
  outcome: AccountMatch["outcome"] | null,
  forfeited: boolean,
  t: Translate,
): string {
  if (outcome === null) return NO_VALUE;
  const text = t(`outcome_game.${outcome}`);
  return forfeited ? t("result.forfeited", { outcome: text }) : text;
}

function Matches({ matches }: { matches: AccountMatch[] }) {
  const { t, label, locale } = useAdmin();
  if (matches.length === 0)
    return <p class="resource-state caption">{t("player.no_matches")}</p>;
  return (
    <TableScroll label={t("player.matches")}>
      <thead>
        <tr>
          <th scope="col">{t("match.id")}</th>
          <th scope="col">{t("match.mode")}</th>
          <th scope="col">{t("match.ended_at")}</th>
          <th scope="col">{t("match.outcome")}</th>
          <th scope="col">{t("match.opened_safe")}</th>
          <th scope="col">{t("match.reason")}</th>
          <th scope="col">{t("match.rank")}</th>
        </tr>
      </thead>
      <tbody>
        {matches.map((match) => (
          <tr key={match.match_id}>
            <th scope="row">
              <AppLink href={matchPath(match.match_id)}>
                <MatchId id={match.match_id} />
              </AppLink>
            </th>
            <td>
              {modeText(match.mode, match.participants, match.with_bot, t)}
            </td>
            <td class="mono">{dateTime(match.ended_at, locale)}</td>
            <td class={`outcome-game outcome-game--${match.outcome}`}>
              {outcomeText(match.outcome, match.forfeited, t)}
            </td>
            <td class="mono">{match.opened_safe ?? NO_VALUE}</td>
            <td>{label("end", match.reason)}</td>
            <td class="mono">{rankText(match.rank, match.tied, t)}</td>
          </tr>
        ))}
      </tbody>
    </TableScroll>
  );
}

type Open =
  | { kind: "issue"; measure: IssueKind; duration: SanctionDuration }
  | { kind: "lift"; sanction: SanctionView };

const DONE: Record<CommandResult, "success" | "warning"> = {
  applied: "success",
  unchanged: "warning",
  not_found: "warning",
  conflict: "warning",
};

/** Opening this screen is recorded in the audit log before anything is shown. */
export function Player({ id }: { id: string }) {
  const { services, t, locale } = useAdmin();
  const [detail, reload] = useResource(() => services.api.account(id));
  const measures = useMeasures();
  const [open, setOpen] = useState<Open>();
  const [done, setDone] = useState<CommandResult>();
  const account = detail.value?.account;
  const issue = (measure: IssueKind, duration: SanctionDuration = "7d") => {
    setDone(undefined);
    setOpen({ kind: "issue", measure, duration });
  };
  const outcome = {
    onClose: () => setOpen(undefined),
    onFailed: (code: string) => {
      if (code === "not_found") void reload();
    },
    onDone: (result: CommandResult) => {
      setOpen(undefined);
      setDone(result);
      void reload();
    },
  };
  return (
    <PageLayout
      title={
        account ? (account.nickname ?? t("seat.unnamed")) : t("player.title")
      }
      caption={id}
      action={
        <div class="page-actions">
          <AppLink href="/players" class="back-link">
            {t("player.back")}
          </AppLink>
          {account && measures.timed && (
            <>
              <Button onClick={() => issue("account_reset_nickname")}>
                {t("measure.reset")}
              </Button>
              <Button onClick={() => issue("account_exclude_ranking")}>
                {t("measure.exclude")}
              </Button>
              <Button
                variant="primary"
                onClick={() => issue("account_suspend")}
              >
                {t("measure.suspend")}
              </Button>
            </>
          )}
          {account && measures.endless && (
            <Button
              variant="danger"
              onClick={() => issue("account_suspend", "permanent")}
            >
              {t("measure.permanent")}
              <span class="badge badge--owner">owner</span>
            </Button>
          )}
        </div>
      }
    >
      <p class="audited caption">{t("player.audited")}</p>
      {done && <Notice tone={DONE[done]}>{t(`command.done_${done}`)}</Notice>}
      {account && open?.kind === "issue" && (
        <IssueDialog
          account={account}
          kind={open.measure}
          duration={open.duration}
          {...outcome}
        />
      )}
      {open?.kind === "lift" && (
        <LiftDialog sanction={open.sanction} {...outcome} />
      )}
      <Loaded
        resource={detail}
        reload={() => void reload()}
        messages={{ not_found: "lookup.not_found" }}
      >
        {(value) => (
          <div class="columns columns--wide">
            <div class="stack">
              <section aria-labelledby="player-facts">
                <h2 id="player-facts" class="visually-hidden">
                  {t("player.facts")}
                </h2>
                <ActiveMeasures sanctions={value.sanctions} />
                <Facts
                  items={[
                    [
                      t("player.id"),
                      <span class="mono">{value.account.id}</span>,
                    ],
                    [
                      t("player.joined"),
                      <span class="mono">{value.account.created_on}</span>,
                    ],
                    [
                      t("player.last_seen"),
                      <span class="mono">{value.account.last_seen_on}</span>,
                    ],
                  ]}
                />
              </section>
              <section class="card" aria-labelledby="player-matches">
                <header class="card__head">
                  <h2 id="player-matches">{t("player.matches")}</h2>
                  <span class="caption">{t("player.matches_caption")}</span>
                </header>
                <Matches matches={value.matches} />
              </section>
              <section class="card" aria-labelledby="player-measures">
                <header class="card__head">
                  <h2 id="player-measures">{t("measure.history")}</h2>
                  <span class="caption">{t("measure.history_caption")}</span>
                </header>
                <MeasureHistory
                  sanctions={value.sanctions}
                  onLift={(sanction) => {
                    setDone(undefined);
                    setOpen({ kind: "lift", sanction });
                  }}
                />
              </section>
            </div>
            <div class="stack">
              <section aria-labelledby="player-daily" class="stack">
                <h2 id="player-daily" class="section-title">
                  {t("player.daily_section")}
                </h2>
                <Tile
                  label={t("player.daily")}
                  value={count(value.daily_records, locale)}
                />
                <Tile
                  label={t("player.daily_invalidated")}
                  value={count(value.daily_invalidated, locale)}
                  tone={value.daily_invalidated > 0 ? "warning" : undefined}
                />
                <Tile
                  label={t("player.daily_ranking")}
                  value={
                    value.sanctions.some(
                      (sanction) =>
                        sanction.state === "active" &&
                        sanction.kind === "ranking_exclusion",
                    )
                      ? t("measure.active_ranking_exclusion")
                      : t("player.ranked")
                  }
                />
              </section>
              <aside class="card card--dashed" aria-labelledby="player-absent">
                <h2 id="player-absent">{t("player.absent")}</h2>
                <p class="caption">{t("player.absent_text")}</p>
              </aside>
            </div>
          </div>
        )}
      </Loaded>
    </PageLayout>
  );
}
