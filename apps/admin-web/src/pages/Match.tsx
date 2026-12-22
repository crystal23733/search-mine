import type { MatchPlayer } from "@liar/admin-protocol";
import { playerPath } from "../routes";
import { clock, NO_VALUE } from "../services/format";
import { dateTime } from "../services/time";
import { AppLink } from "../ui/atoms/AppLink";
import { lastSix } from "../ui/atoms/MatchId";
import { useAdmin } from "../ui/context";
import { Facts } from "../ui/molecules/Facts";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";
import { modeText, outcomeText, rankText } from "./Player";

function Who({ player }: { player: MatchPlayer }) {
  const { t } = useAdmin();
  if (player.kind === "bot") return <>{t("seat.bot")}</>;
  if (player.kind === "deleted" || !player.account_id)
    return <span class="caption">{t("seat.deleted")}</span>;
  return (
    <AppLink href={playerPath(player.account_id)}>
      {player.nickname ?? t("seat.unnamed")}
    </AppLink>
  );
}

/** A finished match as it was stored: no seed, board or move is part of it. */
export function Match({ id }: { id: string }) {
  const { services, t, label, locale } = useAdmin();
  const [detail, reload] = useResource(() => services.api.matchDetail(id));
  return (
    <PageLayout
      title={t("match.title", { id: lastSix(id) })}
      caption={id}
      action={
        <AppLink href="/players" class="back-link">
          {t("player.back")}
        </AppLink>
      }
    >
      <p class="audited caption">{t("match.audited")}</p>
      <Loaded
        resource={detail}
        reload={() => void reload()}
        messages={{ not_found: "lookup.not_found" }}
      >
        {(value) => (
          <div class="stack">
            <section aria-labelledby="match-facts">
              <h2 id="match-facts" class="visually-hidden">
                {t("match.facts")}
              </h2>
              <Facts
                items={[
                  [
                    t("match.mode"),
                    modeText(value.mode, value.participants, false, t),
                  ],
                  [t("match.reason"), label("end", value.reason)],
                  [
                    t("match.ended_at"),
                    <span class="mono">
                      {dateTime(value.ended_at, locale)}
                    </span>,
                  ],
                  [
                    t("match.duration"),
                    <span class="mono">
                      {value.duration_ms === null
                        ? NO_VALUE
                        : clock(value.duration_ms / 1000)}
                    </span>,
                  ],
                  [
                    t("match.rules"),
                    <span class="mono" title={value.rules_hash}>
                      {value.rules_hash.slice(0, 12)}…
                    </span>,
                  ],
                ]}
              />
            </section>
            <section class="card" aria-labelledby="match-players">
              <header class="card__head">
                <h2 id="match-players">{t("match.players")}</h2>
                <span class="caption">{t("match.players_caption")}</span>
              </header>
              <TableScroll label={t("match.players")}>
                <thead>
                  <tr>
                    <th scope="col">{t("match.seat")}</th>
                    <th scope="col">{t("match.player")}</th>
                    <th scope="col">{t("match.outcome")}</th>
                    <th scope="col">{t("match.opened_safe")}</th>
                    <th scope="col">{t("match.rank")}</th>
                  </tr>
                </thead>
                <tbody>
                  {value.players.map((player) => (
                    <tr key={player.seat}>
                      <th scope="row" class="mono">
                        {player.seat + 1}
                      </th>
                      <td>
                        <Who player={player} />
                      </td>
                      <td>
                        {outcomeText(player.outcome, player.forfeited, t)}
                      </td>
                      <td class="mono">{player.opened_safe ?? NO_VALUE}</td>
                      <td class="mono">
                        {rankText(player.rank, player.tied, t)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </TableScroll>
            </section>
          </div>
        )}
      </Loaded>
    </PageLayout>
  );
}
