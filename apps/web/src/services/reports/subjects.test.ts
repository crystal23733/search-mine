// @vitest-environment node
import type { LobbyResponse, RoomView } from "@liar/protocol";
import { describe, expect, test } from "vitest";
import {
  memberSubjects,
  opponentSubject,
  reportBlock,
  standingSubjects,
} from "./subjects";

const MATCH = "c0000000-0000-4000-8000-000000000001";
const ROOM = "b0000000-0000-4000-8000-000000000001";
const ROUND = "b0000000-0000-4000-8000-000000000002";

const matched = (opponent: "human" | "bot", own_seat = 1): LobbyResponse => ({
  v: 1,
  server_time_ms: 1,
  state: { type: "matched", match_id: MATCH, own_seat, opponent },
});
const ended = { result: { reason: "clear", outcome: "win", completed: true } };

function room(overrides: Partial<RoomView> = {}): RoomView {
  return {
    room_id: ROOM,
    revision: "4",
    code: "ABCD2345",
    options: { title: "Night owls", visibility: "public", capacity: 4 },
    phase: "waiting",
    own_seat: 1,
    host_seat: 0,
    members: [
      { seat: 0, nickname: "Host", ready: true, in_round: false },
      { seat: 1, nickname: "Me", ready: false, in_round: false },
      { seat: 3, nickname: "Rude", ready: true, in_round: false },
    ],
    round: null,
    expires_at_ms: null,
    ...overrides,
  };
}

describe("the 1:1 opponent", () => {
  test("is reported by the seat across from ours once a saved match is over", () => {
    expect(
      opponentSubject({
        lobby: matched("human", 1),
        view: ended as never,
        recording: "saved",
        personalResult: null,
      }),
    ).toEqual({
      key: `match:${MATCH}:0`,
      context: { kind: "match", match_id: MATCH, seat: 0 },
      name: null,
      reasons: ["abusive_play", "cheating_suspected"],
    });
    // A result read back from the server is saved as well.
    expect(
      opponentSubject({
        lobby: matched("human", 0),
        view: null,
        recording: null,
        personalResult: { match_id: MATCH } as never,
      })?.context,
    ).toEqual({ kind: "match", match_id: MATCH, seat: 1 });
  });

  test("is not offered against a bot, while playing, or before the result is saved", () => {
    const base = {
      lobby: matched("human"),
      view: ended as never,
      recording: "saved" as const,
      personalResult: null,
    };
    expect(opponentSubject({ ...base, lobby: matched("bot") })).toBeNull();
    expect(
      opponentSubject({ ...base, view: { result: null } as never }),
    ).toBeNull();
    expect(opponentSubject({ ...base, recording: "pending" })).toBeNull();
    expect(opponentSubject({ ...base, recording: "failed" })).toBeNull();
    expect(opponentSubject({ ...base, lobby: null })).toBeNull();
  });
});

describe("a room", () => {
  test("offers every other member's name, and the host's room name too", () => {
    expect(memberSubjects(room())).toEqual([
      {
        key: `room:${ROOM}:0`,
        context: { kind: "room", room_id: ROOM, seat: 0 },
        name: "Host",
        reasons: ["offensive_nickname", "offensive_room_name"],
      },
      {
        key: `room:${ROOM}:3`,
        context: { kind: "room", room_id: ROOM, seat: 3 },
        name: "Rude",
        reasons: ["offensive_nickname"],
      },
    ]);
    for (const phase of ["preparing", "results"] as const)
      expect(memberSubjects(room({ phase }))).toHaveLength(2);
  });

  test("offers nothing while a round counts down or is played", () => {
    for (const phase of ["countdown", "playing"] as const)
      expect(memberSubjects(room({ phase }))).toEqual([]);
  });

  test("reports a saved round by its seats, with the name only when one was shown", () => {
    const standings = [
      { seat: 0, nickname: "Host", rank: 1, opened_safe: 30, forfeited: false },
      { seat: 2, nickname: "Me", rank: 2, opened_safe: 20, forfeited: false },
      { seat: 1, nickname: null, rank: 3, opened_safe: 10, forfeited: false },
    ];
    const finished = (recording: "saved" | "pending" | "failed") =>
      room({
        phase: "results",
        round: { round_id: ROUND, seat: 2 },
        result_summary: {
          result: { reason: "clear", winner: 0, standings },
          recording,
        },
      });
    expect(standingSubjects(finished("saved"))).toEqual([
      {
        key: `match:${ROUND}:0`,
        context: { kind: "match", match_id: ROUND, seat: 0 },
        name: "Host",
        reasons: ["abusive_play", "cheating_suspected", "offensive_nickname"],
      },
      {
        key: `match:${ROUND}:1`,
        context: { kind: "match", match_id: ROUND, seat: 1 },
        name: null,
        reasons: ["abusive_play", "cheating_suspected"],
      },
    ]);
    expect(standingSubjects(finished("pending"))).toEqual([]);
    expect(standingSubjects(finished("failed"))).toEqual([]);
    expect(standingSubjects(room())).toEqual([]);
  });
});

describe("a report button", () => {
  const open = {
    available: true,
    enabled: true,
    signedIn: true,
    online: true,
  };
  test("works only when signed in, online and the server takes reports", () => {
    expect(reportBlock(open)).toBeNull();
    expect(reportBlock({ ...open, signedIn: false })).toBe("signIn");
    expect(reportBlock({ ...open, online: false })).toBe("offline");
    expect(reportBlock({ ...open, enabled: false })).toBe("off");
    // Not knowing yet whether reports are taken is the same as their being off.
    expect(reportBlock({ ...open, enabled: false })).toBe("off");
    expect(reportBlock({ ...open, available: false })).toBe("off");
    // Signing in comes first: it is the one the player can do something about.
    expect(
      reportBlock({ ...open, signedIn: false, online: false, enabled: false }),
    ).toBe("signIn");
  });
});
