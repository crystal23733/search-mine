import type { AccountMatch } from "@liar/admin-protocol";
import { matchPath } from "../routes";
import { count, NO_VALUE } from "../services/format";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { MatchId } from "../ui/atoms/MatchId";
import { useAdmin } from "../ui/context";
import { Facts } from "../ui/molecules/Facts";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { Tile } from "../ui/molecules/Tile";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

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

/** Opening this screen is recorded in the audit log before anything is shown. */
export function Player({ id }: { id: string }) {
  const { services, t, locale } = useAdmin();
  const [detail, reload] = useResource(() => services.api.account(id));
  const account = detail.value?.account;
  return (
    <PageLayout
      title={
        account ? (account.nickname ?? t("seat.unnamed")) : t("player.title")
      }
      caption={id}
      action={
        <AppLink href="/players" class="back-link">
          {t("player.back")}
        </AppLink>
      }
    >
      <p class="audited caption">{t("player.audited")}</p>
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
            </div>
            <div class="stack">
              <Tile
                label={t("player.daily")}
                value={count(value.daily_records, locale)}
              />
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
