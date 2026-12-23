import type { AccountRestriction } from "@liar/protocol";
import type { Locale } from "./locale";
import { int, one, optional, struct, type Decode } from "./wire-decode";

/**
 * The game server refused an entry because the account is suspended. The lobby, rooms and
 * the official daily each send it in their own shape; every client turns it into this one.
 */
export class AccountRestricted extends Error {
  readonly code = "account_restricted";
  constructor(readonly restriction: AccountRestriction) {
    super("account_restricted");
  }
}

/** Unknown kinds, reasons or extra fields are an unreadable answer, not a restriction. */
export const decodeRestriction: Decode<AccountRestriction> = struct({
  kind: one("play_suspension"),
  ends_at: optional(int()),
  reason: one(
    "offensive_nickname",
    "offensive_room_name",
    "abusive_play",
    "cheating_suspected",
  ),
});

export function restrictionOf(error: unknown): AccountRestriction | null {
  return error instanceof AccountRestricted ? error.restriction : null;
}

/** The end in the player's language and the device's time zone, named; null when it has none. */
export function endText(
  locale: Locale,
  endsAt: number | null,
  timeZone?: string,
): string | null {
  if (endsAt === null) return null;
  return new Intl.DateTimeFormat(locale, {
    year: "numeric",
    month: "long",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
    timeZoneName: "short",
    ...(timeZone ? { timeZone } : {}),
  }).format(new Date(endsAt * 1000));
}
