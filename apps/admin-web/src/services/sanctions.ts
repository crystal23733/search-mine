import type {
  AccountSummary,
  ActionReason,
  ReversalReason,
  SanctionDuration,
  SanctionView,
} from "@liar/admin-protocol";

export const ACTION_REASONS: readonly ActionReason[] = [
  "offensive_nickname",
  "offensive_room_name",
  "abusive_play",
  "cheating_suspected",
];
export const REVERSAL_REASONS: readonly ReversalReason[] = [
  "issued_in_error",
  "appeal_accepted",
  "early_release",
];
export const DURATIONS: readonly SanctionDuration[] = [
  "1d",
  "3d",
  "7d",
  "30d",
  "permanent",
];

/** The operator service keeps at most this many characters of a note, in the audit log only. */
export const MEMO_LIMIT = 200;
const MEMO_BYTES = 4 * MEMO_LIMIT;

const fold = (value: string) => value.trim().normalize("NFC");
const segments = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/** Characters as a person counts them, after the trimming the server does. */
export function memoLength(memo: string): number {
  return [...segments.segment(fold(memo))].length;
}
export function memoFits(memo: string): boolean {
  return (
    memoLength(memo) <= MEMO_LIMIT &&
    new TextEncoder().encode(fold(memo)).length <= MEMO_BYTES
  );
}

type Named = Pick<AccountSummary, "id" | "nickname">;

/** What has to be typed again before a measure without an end. */
export function retypeTarget(account: Named): string {
  return account.nickname ?? account.id.slice(-6);
}
/** The same comparison the operator service makes; it decides, this only enables the button. */
export function confirms(typed: string, account: Named): boolean {
  if (account.nickname === null)
    return fold(typed).toLowerCase() === account.id.slice(-6).toLowerCase();
  return fold(typed).toLowerCase() === fold(account.nickname).toLowerCase();
}

export function isPermanent(sanction: SanctionView): boolean {
  return sanction.kind !== "nickname_reset" && sanction.ends_at === null;
}

/**
 * One key per command: sending the same command again, after an answer that never came,
 * reuses it so the game server applies it once. Any change makes it a new command.
 */
export class CommandKeys {
  private last?: { content: string; key: string };
  constructor(
    private readonly make: () => string = () => crypto.randomUUID(),
  ) {}
  key(content: string): string {
    if (this.last?.content !== content)
      this.last = { content, key: this.make() };
    return this.last.key;
  }
}
