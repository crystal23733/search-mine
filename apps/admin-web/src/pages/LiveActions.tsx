import type {
  ActionReason,
  AdminErrorCode,
  CommandResult,
  LiveMatchView,
  LiveRoom,
  VoidReason,
} from "@liar/admin-protocol";
import { clock } from "../services/format";
import { tailMatches, VOID_REASONS } from "../services/reports";
import { ACTION_REASONS } from "../services/sanctions";
import { lastSix } from "../ui/atoms/MatchId";
import { useAdmin } from "../ui/context";
import { CommandDialog } from "../ui/organisms/CommandDialog";

export interface LiveOutcome {
  onClose(): void;
  onFailed(code: AdminErrorCode): void;
  onDone(result: CommandResult): void;
}

/** A room with a round counting down or under way closes only once the round is over. */
export const closesAfterRound = (room: LiveRoom) =>
  room.phase === "countdown" || room.phase === "playing";

export type RoomMeasure = "room_close" | "room_reset_name";

/** Names the room and its host; nothing is typed again for a room. */
export function RoomDialog({
  room,
  measure,
  onDone,
  ...outcome
}: { room: LiveRoom; measure: RoomMeasure } & LiveOutcome) {
  const { t } = useAdmin();
  const later = measure === "room_close" && closesAfterRound(room);
  const action =
    measure === "room_reset_name"
      ? "room.reset_name"
      : later
        ? "room.close_after"
        : "room.close";
  return (
    <CommandDialog<ActionReason>
      {...outcome}
      onDone={(result) => onDone(result)}
      tone={measure === "room_close" ? "danger" : "default"}
      title={t(`${action}_title`, { title: room.title })}
      caption={t(`${action}_caption`, { host: room.host_nickname })}
      facts={[
        [t("live.room_title"), room.title],
        [t("live.host"), room.host_nickname],
        [t("live.members"), `${room.members} / ${room.capacity}`],
        [t("live.phase"), t(`phase.${room.phase}`)],
      ]}
      confirm={t(action)}
      reasons={ACTION_REASONS}
      reasonLabel={t("command.reason")}
      reasonShown={false}
      reasonPrefix="action_reason"
      reauth={false}
      command={(reason) => ({ kind: measure, room_id: room.room_id, reason })}
    />
  );
}

/**
 * The owner's void: every player is named, the end of the match ID is typed again, and a fresh
 * passkey is needed. The whole ID is what is sent.
 */
export function VoidDialog({
  match,
  onDone,
  ...outcome
}: { match: LiveMatchView } & LiveOutcome) {
  const { t } = useAdmin();
  const tail = lastSix(match.match_id);
  const kind =
    match.kind === "race"
      ? t("live.kind_race", { count: match.participants.length })
      : t(`live.kind_${match.kind}`);
  return (
    <CommandDialog<VoidReason>
      {...outcome}
      onDone={(result) => onDone(result)}
      tone="danger"
      title={t("void.title")}
      caption={t("void.caption")}
      facts={[
        [
          t("live.match_id"),
          <span class="match-id match-id--full mono">
            {match.match_id.slice(0, -6)}
            <mark>{tail}</mark>
          </span>,
        ],
        [t("live.kind"), kind],
        [
          t("live.elapsed"),
          <span class="mono">{clock(match.elapsed_seconds)}</span>,
        ],
        [
          t("void.participants"),
          <ul class="chips" aria-label={t("void.participants")}>
            {match.participants.map((seat, index) => (
              <li
                key={index}
                class={`chip ${seat.account_id ? "" : "chip--bot"}`}
              >
                <span class="mono caption">{index + 1}</span>{" "}
                {seat.account_id
                  ? (seat.nickname ?? t("seat.unnamed"))
                  : t("seat.bot")}
              </li>
            ))}
          </ul>,
        ],
      ]}
      warning={t("void.warning")}
      confirm={t("void.action")}
      reasons={VOID_REASONS}
      reasonLabel={t("command.reason")}
      reasonShown={false}
      reasonPrefix="void_reason"
      reauth
      retype={{
        label: t("void.retype", { tail }),
        hint: t("void.retype_hint"),
        matches: (typed) => tailMatches(typed, match.match_id),
      }}
      command={(reason) => ({
        kind: "match_void",
        match_id: match.match_id,
        reason,
      })}
    />
  );
}
