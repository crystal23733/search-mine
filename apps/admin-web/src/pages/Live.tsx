import type {
  LiveMatchView,
  LiveParticipant,
  LiveRoom,
  SeatConnection,
} from "@liar/admin-protocol";
import { useEffect, useRef, useState } from "preact/hooks";
import { playerPath } from "../routes";
import { clock, count, NO_VALUE, short } from "../services/format";
import type { MessageKey } from "../services/i18n";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { lastSix, MatchId } from "../ui/atoms/MatchId";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { useRefresh, useResource } from "../ui/useResource";

/** A seat's name: a link to the account when this role may read players. */
function SeatName({ seat }: { seat: LiveParticipant }) {
  const { t } = useAdmin();
  const { permissions } = useSession();
  if (!seat.account_id)
    return <span class="chip chip--bot">{t("seat.bot")}</span>;
  const name = seat.nickname ?? t("seat.unnamed");
  return permissions.includes("read_players") ? (
    <AppLink href={playerPath(seat.account_id)} class="chip">
      {name}
    </AppLink>
  ) : (
    <span class="chip">{name}</span>
  );
}

/** A seat that is away is named; one that is connected needs no word. */
const AWAY: Record<SeatConnection, { label: MessageKey; tone: string } | null> =
  {
    connected: null,
    reconnecting: { label: "seat.reconnecting", tone: "seat__state--warning" },
    left: { label: "seat.left", tone: "seat__state--muted" },
  };

/** A seat with what its opponents already see: safe cells opened and whether it is away. */
function Seat({
  seat,
  safeCells,
}: {
  seat: LiveParticipant;
  safeCells: number | null;
}) {
  const { t, locale } = useAdmin();
  const away = seat.connection && AWAY[seat.connection];
  return (
    <li class="seat">
      <SeatName seat={seat} />
      <span class="seat__progress">
        <span class="visually-hidden"> · {t("seat.opened")} </span>
        {seat.opened_safe === null || safeCells === null
          ? NO_VALUE
          : `${count(seat.opened_safe, locale)} / ${count(safeCells, locale)}`}
      </span>
      {away && (
        <>
          <span class="visually-hidden"> · </span>
          <span class={`seat__state ${away.tone}`}>{t(away.label)}</span>
        </>
      )}
    </li>
  );
}

function kind(match: LiveMatchView, t: ReturnType<typeof useAdmin>["t"]) {
  return match.kind === "race"
    ? t("live.kind_race", { count: match.participants.length })
    : t(`live.kind_${match.kind}`);
}

/** Pages of fifty, by the cursor the game server gave; a refresh stays on the same page. */
function usePaged<T extends { next: string | null }>(
  load: (cursor: string | undefined, background: boolean) => Promise<T>,
) {
  const [cursor, setCursor] = useState<string>();
  const [page, reload] = useResource((background) => load(cursor, background));
  useRefresh(reload);
  const shown = useRef(cursor);
  useEffect(() => {
    if (shown.current === cursor) return;
    shown.current = cursor;
    void reload();
  }, [cursor]);
  return { page, reload, cursor, setCursor };
}

function Pager({
  next,
  first,
  onNext,
  onFirst,
  busy,
}: {
  next: string | null;
  first: boolean;
  onNext(): void;
  onFirst(): void;
  busy: boolean;
}) {
  const { t } = useAdmin();
  if (!next && first) return null;
  return (
    <div class="card__foot">
      {!first && (
        <Button disabled={busy} onClick={onFirst}>
          {t("live.first")}
        </Button>
      )}
      {next && (
        <Button disabled={busy} onClick={onNext}>
          {t("live.next")}
        </Button>
      )}
    </div>
  );
}

function Matches() {
  const { services, t } = useAdmin();
  const { page, reload, cursor, setCursor } = usePaged((after, background) =>
    services.api.liveMatches(after, background),
  );
  return (
    <section class="card" aria-labelledby="live-matches">
      <header class="card__head">
        <h2 id="live-matches">{t("live.matches")}</h2>
        <span class="caption">{t("live.matches_caption")}</span>
      </header>
      <Loaded resource={page} reload={() => void reload()}>
        {(value) =>
          value.matches.length === 0 ? (
            <p class="resource-state caption">{t("live.no_matches")}</p>
          ) : (
            <TableScroll
              label={t("live.matches")}
              busy={page.kind === "loading"}
            >
              <thead>
                <tr>
                  <th scope="col">{t("live.match_id")}</th>
                  <th scope="col">{t("live.kind")}</th>
                  <th scope="col">{t("live.elapsed")}</th>
                  <th scope="col">{t("live.players")}</th>
                </tr>
              </thead>
              <tbody>
                {value.matches.map((match) => (
                  <tr key={match.match_id}>
                    <th scope="row">
                      <MatchId id={match.match_id} />
                    </th>
                    <td>{kind(match, t)}</td>
                    <td class="mono">{clock(match.elapsed_seconds)}</td>
                    <td>
                      <ul
                        class="chips"
                        aria-label={t("live.seats", {
                          id: lastSix(match.match_id),
                        })}
                      >
                        {match.participants.map((seat, index) => (
                          <Seat
                            key={index}
                            seat={seat}
                            safeCells={match.safe_cells}
                          />
                        ))}
                      </ul>
                    </td>
                  </tr>
                ))}
              </tbody>
            </TableScroll>
          )
        }
      </Loaded>
      {page.value && (
        <Pager
          next={page.value.next}
          first={cursor === undefined}
          busy={page.kind === "loading"}
          onNext={() => setCursor(page.value?.next ?? undefined)}
          onFirst={() => setCursor(undefined)}
        />
      )}
    </section>
  );
}

function Room({ room }: { room: LiveRoom }) {
  const { t } = useAdmin();
  return (
    <tr>
      <th scope="row" class="mono" title={room.room_id}>
        {short(room.room_id)}
      </th>
      <td>{t(room.public ? "live.public" : "live.private")}</td>
      <td class="strong">{room.title}</td>
      <td class="mono">
        {room.members} / {room.capacity}
      </td>
      <td>
        <span class={`phase phase--${room.phase}`}>
          {t(`phase.${room.phase}`)}
        </span>
      </td>
      <td>{room.host_nickname}</td>
    </tr>
  );
}

function Rooms() {
  const { services, t } = useAdmin();
  const { page, reload, cursor, setCursor } = usePaged((after, background) =>
    services.api.liveRooms(after, background),
  );
  return (
    <section class="card" aria-labelledby="live-rooms">
      <header class="card__head">
        <h2 id="live-rooms">{t("live.rooms")}</h2>
        <span class="caption">{t("live.rooms_caption")}</span>
      </header>
      <Loaded resource={page} reload={() => void reload()}>
        {(value) =>
          value.rooms.length === 0 ? (
            <p class="resource-state caption">{t("live.no_rooms")}</p>
          ) : (
            <TableScroll label={t("live.rooms")} busy={page.kind === "loading"}>
              <thead>
                <tr>
                  <th scope="col">{t("live.room_id")}</th>
                  <th scope="col">{t("live.visibility")}</th>
                  <th scope="col">{t("live.room_title")}</th>
                  <th scope="col">{t("live.members")}</th>
                  <th scope="col">{t("live.phase")}</th>
                  <th scope="col">{t("live.host")}</th>
                </tr>
              </thead>
              <tbody>
                {value.rooms.map((room) => (
                  <Room key={room.room_id} room={room} />
                ))}
              </tbody>
            </TableScroll>
          )
        }
      </Loaded>
      {page.value && (
        <Pager
          next={page.value.next}
          first={cursor === undefined}
          busy={page.kind === "loading"}
          onNext={() => setCursor(page.value?.next ?? undefined)}
          onFirst={() => setCursor(undefined)}
        />
      )}
    </section>
  );
}

export function Live() {
  const { t } = useAdmin();
  return (
    <PageLayout title={t("live.title")} caption={t("live.caption")}>
      <div class="stack">
        <Matches />
        <Rooms />
      </div>
    </PageLayout>
  );
}
