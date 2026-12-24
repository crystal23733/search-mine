import { useEffect, useMemo, useState } from "preact/hooks";
import type { RoomView, RoundResult } from "@liar/protocol";
import type { RequestOwner } from "../services/auth/requests";
import type { RoomPort } from "../services/rooms/types";
import { RoundController } from "../services/rooms/round-controller";
import { useUi } from "../ui/context";
import { useSnapshot } from "../ui/useSnapshot";
import { Board } from "../ui/organisms/Board";
import { AttackButton } from "../ui/organisms/AttackButton";
import { CompactCombatHud } from "../ui/organisms/CompactCombatHud";
import { ArtIcon } from "../ui/atoms/ArtIcon";
import { ResultArtwork } from "../ui/atoms/ResultArtwork";
import { Card } from "../ui/atoms/Card";
import { MatchLayout } from "../ui/templates/MatchLayout";
import { roundMessage, roundOutcome } from "./round-outcome";
import type { ReportSubject } from "../services/reports/subjects";
import { ReportButton } from "../ui/organisms/ReportButton";

export function RoomRound({
  room,
  port,
  owner,
}: {
  room: RoomView;
  port: RoomPort;
  owner: RequestOwner;
}) {
  const { t, services } = useUi();
  const roomId = room.room_id;
  const roundId = room.round!.round_id;
  const seat = room.round!.seat;
  const controller = useMemo(
    () =>
      new RoundController(services.auth, port, owner, {
        roomId,
        roundId,
        seat,
      }),
    [
      services.auth,
      port,
      owner.accountId,
      owner.revision,
      roomId,
      roundId,
      seat,
    ],
  );
  const state = useSnapshot(controller);
  const [locked, setLocked] = useState(false);
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    let release: () => void;
    try {
      release = services.activity.hold();
    } catch {
      setLocked(true);
      return;
    }
    controller.start();
    return () => {
      controller.dispose();
      release();
    };
  }, [services.activity, controller]);
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), 200);
    return () => clearInterval(timer);
  }, []);
  const { view } = state;
  if (
    locked ||
    state.status === "disconnected" ||
    state.status === "reconnecting"
  )
    return <output>{t("queue.disconnected")}</output>;
  if (!view) return <output>{t("rooms.countdown")}</output>;
  if (view.result)
    return (
      <RoundStandings
        result={view.result}
        seat={seat}
        failed={state.recording === "failed"}
      />
    );
  const elapsed = Math.max(0, now - state.receivedAt);
  const time = Math.max(0, Math.ceil((view.remaining_ms - elapsed) / 1000));
  const seconds = Math.max(0, Math.ceil((view.countdown_ms - elapsed) / 1000));
  return (
    <MatchLayout
      action={
        <>
          <CompactCombatHud
            view={view}
            opponents={view.opponents.map((opponent) =>
              opponent.forfeited ? null : opponent.progress.opened_safe,
            )}
            remainingMs={view.remaining_ms - elapsed}
          />
          <AttackButton
            confirmed={state.confirmedAttack}
            disabled={
              view.phase !== "playing" ||
              view.own.stun_ms > 0 ||
              view.own.gauge < view.rules.rules.gauge_capacity ||
              view.forfeited
            }
            onAttack={() => controller.send({ type: "attack" })}
          />
        </>
      }
      summary={
        <Card>
          <h2>{t("rooms.opponents")}</h2>
          <p class="player-label">
            <ArtIcon name="avatar-guardian" class="player-portrait" />
            {t("match.you")}{" "}
            <strong>
              {view.own.cells.filter((cell) => cell.state === "safe").length}/
              {view.rules.rules.width * view.rules.rules.height -
                view.rules.rules.mines}
            </strong>
          </p>
          {view.phase === "countdown" ? (
            <output>{t("match.countdown", { seconds })}</output>
          ) : (
            <p>
              {t("match.time")} {time}
            </p>
          )}
          <ul class="rooms-list">
            {view.opponents.map((opponent) => (
              <li key={opponent.seat} class="rooms-row">
                <span class="player-label">
                  <ArtIcon
                    name={
                      ["avatar-scout", "avatar-striker", "avatar-guardian"][
                        opponent.seat % 3
                      ]
                    }
                    class="player-portrait"
                  />
                  <strong>{opponent.nickname ?? t("rooms.anonymous")}</strong>
                </span>
                <span>
                  {opponent.forfeited
                    ? t("rooms.dnf")
                    : `${t("daily.progress")} ${opponent.progress.opened_safe}`}
                  {!opponent.forfeited &&
                    opponent.progress.reconnect_ms !== null && (
                      <span class="rooms-opponent-status">
                        {t("match.opponentReconnecting", {
                          seconds: Math.max(
                            0,
                            Math.ceil(
                              (opponent.progress.reconnect_ms - elapsed) / 1000,
                            ),
                          ),
                        })}
                      </span>
                    )}
                  {!opponent.forfeited &&
                    opponent.progress.stun_ms > elapsed && (
                      <span class="rooms-opponent-status">
                        {t("board.stun", {
                          seconds: Math.ceil(
                            (opponent.progress.stun_ms - elapsed) / 1000,
                          ),
                        })}
                      </span>
                    )}
                </span>
              </li>
            ))}
          </ul>
          <p class="art-heading">
            <ArtIcon name="icon-attack" />
            {t("match.gauge")} {view.own.gauge}/
            {view.rules.rules.gauge_capacity}
          </p>
          <meter
            aria-label={t("match.gauge")}
            value={view.own.gauge}
            min={0}
            max={view.rules.rules.gauge_capacity}
          />
          {state.rejected && <output>{t("match.rejected")}</output>}
        </Card>
      }
    >
      <Board
        view={view}
        createRenderer={services.boardRenderer}
        onAction={(action) => controller.send(action)}
        disabled={view.forfeited || state.status !== "ready"}
      />
    </MatchLayout>
  );
}

export function RoundStandings({
  result,
  seat,
  failed,
  reports = [],
}: {
  result: RoundResult;
  seat: number;
  failed: boolean;
  /** The players of a saved round who may be reported, by their round seat. */
  reports?: ReportSubject[];
}) {
  const { t } = useUi();
  const place = (entry: RoundResult["standings"][number]) =>
    entry.forfeited
      ? t("rooms.dnf")
      : entry.rank === null
        ? ""
        : t(
            result.standings.filter((standing) => standing.rank === entry.rank)
              .length > 1
              ? "rooms.tied"
              : "rooms.rank",
            { rank: entry.rank },
          );
  return (
    <Card class="rooms-results">
      <ResultArtwork outcome={roundOutcome(result, seat)} />
      <h2>{t("rooms.results")}</h2>
      <p>{t(roundMessage(result))}</p>
      {failed && <p role="alert">{t("queue.recording.failed")}</p>}
      <ul class="rooms-list">
        {result.standings.map((entry) => {
          const report = reports.find(
            (subject) => subject.context.seat === entry.seat,
          );
          return (
            <li class="rooms-row" key={entry.seat}>
              <span>
                <strong>{entry.nickname ?? t("rooms.anonymous")}</strong>
                {entry.seat === seat && ` (${t("match.you")})`}
              </span>
              <span>{place(entry)}</span>
              <span>
                {t("daily.progress")} {entry.opened_safe}
              </span>
              {report && (
                <ReportButton
                  subject={report}
                  round
                  // Hidden names are told apart by their place.
                  name={
                    entry.nickname ??
                    [t("rooms.anonymous"), place(entry)]
                      .filter(Boolean)
                      .join(" · ")
                  }
                />
              )}
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
