import type {
  GameView,
  LobbyResponse,
  PersonalResult,
  RecordingStatus,
  ReportContext,
  RestrictionReason,
  RoomView,
} from "@liar/protocol";

/** One player a screen may report, with the reasons that fit where they were met. */
export interface ReportSubject {
  /** Stable per context and seat, so a sent report stays marked on that screen. */
  key: string;
  context: ReportContext;
  /** The nickname the screen showed, or null when it showed none. */
  name: string | null;
  reasons: RestrictionReason[];
}

const PLAY: RestrictionReason[] = ["abusive_play", "cheating_suspected"];

function subject(
  context: ReportContext,
  name: string | null,
  reasons: RestrictionReason[],
): ReportSubject {
  const id = context.kind === "match" ? context.match_id : context.room_id;
  return {
    key: `${context.kind}:${id}:${context.seat}`,
    context,
    name,
    reasons,
  };
}

/** The other seat of a finished 1:1 match against a person, once its result is saved. */
export function opponentSubject(state: {
  lobby: LobbyResponse | null;
  view: Pick<GameView, "result"> | null;
  recording: RecordingStatus | null;
  personalResult: Pick<PersonalResult, "match_id"> | null;
}): ReportSubject | null {
  const match = state.lobby?.state;
  if (match?.type !== "matched" || match.opponent !== "human") return null;
  const saved = state.personalResult
    ? state.personalResult.match_id === match.match_id
    : Boolean(state.view?.result) && state.recording === "saved";
  if (!saved) return null;
  return subject(
    { kind: "match", match_id: match.match_id, seat: 1 - match.own_seat },
    null,
    PLAY,
  );
}

/** Everyone else in a room between rounds: their names, and the host's room name. */
export function memberSubjects(room: RoomView): ReportSubject[] {
  if (room.phase === "countdown" || room.phase === "playing") return [];
  return room.members
    .filter((member) => member.seat !== room.own_seat)
    .map((member) =>
      subject(
        { kind: "room", room_id: room.room_id, seat: member.seat },
        member.nickname,
        member.seat === room.host_seat
          ? ["offensive_nickname", "offensive_room_name"]
          : ["offensive_nickname"],
      ),
    );
}

/** Everyone else in a saved round's standings, by their seat in that round. */
export function standingSubjects(room: RoomView): ReportSubject[] {
  const summary = room.result_summary;
  if (!room.round || !summary || summary.recording !== "saved") return [];
  const round = room.round;
  return summary.result.standings
    .filter((standing) => standing.seat !== round.seat)
    .map((standing) =>
      subject(
        { kind: "match", match_id: round.round_id, seat: standing.seat },
        standing.nickname ?? null,
        standing.nickname ? [...PLAY, "offensive_nickname"] : PLAY,
      ),
    );
}

export type ReportBlock = "signIn" | "offline" | "off";

/** Why a report button cannot be used now, or null when it can. */
export function reportBlock(state: {
  /** This build can send reports at all. */
  available: boolean;
  /** The server said it takes reports; unknown counts as no. */
  enabled: boolean;
  signedIn: boolean;
  online: boolean;
}): ReportBlock | null {
  if (!state.signedIn) return "signIn";
  if (!state.online) return "offline";
  if (!state.available || !state.enabled) return "off";
  return null;
}
