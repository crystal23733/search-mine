import type {
  NoticeText,
  ServiceReason,
  SwitchKey,
} from "@liar/admin-protocol";

/** The game's languages in the order it offers them; English is always written. */
export const NOTICE_LOCALES = [
  "en",
  "ko",
  "ja",
  "zh-CN",
  "es",
  "pt-BR",
  "de",
  "fr",
] as const;
export type NoticeLocale = (typeof NOTICE_LOCALES)[number];
/** Each language named in itself, so it reads the same in both console languages. */
export const LOCALE_NAMES: Record<NoticeLocale, string> = {
  en: "English",
  ko: "한국어",
  ja: "日本語",
  "zh-CN": "简体中文",
  es: "Español",
  "pt-BR": "Português (Brasil)",
  de: "Deutsch",
  fr: "Français",
};

export const SERVICE_REASONS: readonly ServiceReason[] = [
  "planned_maintenance",
  "incident_response",
  "service_announcement",
  "abuse_mitigation",
  "issued_in_error",
];
export const SWITCH_KEYS: readonly SwitchKey[] = [
  "quick_match",
  "friend_rooms",
  "multiplayer_rooms",
  "bot_backfill",
  "daily_official",
  "player_reports",
  "ads",
];

export const TITLE_LIMIT = 40;
export const BODY_LIMIT = 280;
const TITLE_BYTES = 160;
const BODY_BYTES = 1_120;
const BODY_BREAKS = 4;
export const NOTICE_SPAN = 30 * 86_400;
export const MAINTENANCE_SHORTEST = 5 * 60;
export const MAINTENANCE_LONGEST = 24 * 3_600;

export interface DraftText {
  title: string;
  body: string;
}
export type Draft = Record<NoticeLocale, DraftText>;
export function emptyDraft(): Draft {
  return Object.fromEntries(
    NOTICE_LOCALES.map((locale) => [locale, { title: "", body: "" }]),
  ) as Draft;
}

const fold = (value: string) => value.trim().normalize("NFC");
const segments = new Intl.Segmenter(undefined, { granularity: "grapheme" });
/** Characters as a player counts them, after the trimming the server does. */
export function textLength(value: string): number {
  return [...segments.segment(fold(value))].length;
}
/** Control, zero-width and direction characters, which could hide or reorder the text. */
const HIDDEN =
  /[\p{Cc}\u00ad\u061c\u180e\u200b-\u200f\u2028-\u202e\u2060-\u206f\ufeff]/u;

function fits(value: string, limit: number, bytes: number, breaks: number) {
  const text = fold(value);
  const length = textLength(value);
  return (
    length > 0 &&
    length <= limit &&
    new TextEncoder().encode(text).length <= bytes &&
    !HIDDEN.test(text.replaceAll("\n", "")) &&
    text.split("\n").length - 1 <= breaks
  );
}
export function titleFits(title: string): boolean {
  return fits(title, TITLE_LIMIT, TITLE_BYTES, 0);
}
export function bodyFits(body: string): boolean {
  return fits(body, BODY_LIMIT, BODY_BYTES, BODY_BREAKS);
}
export function written(text: DraftText): boolean {
  return fold(text.title) !== "" || fold(text.body) !== "";
}

/**
 * The texts to send: each language written in full, English among them. The game server
 * checks the same rules again; this only keeps the button off until they hold.
 */
export function noticeTexts(draft: Draft): NoticeText[] | undefined {
  const texts: NoticeText[] = [];
  for (const locale of NOTICE_LOCALES) {
    const text = draft[locale];
    if (!written(text)) continue;
    if (!titleFits(text.title) || !bodyFits(text.body)) return undefined;
    texts.push({ locale, title: fold(text.title), body: fold(text.body) });
  }
  return texts.some((text) => text.locale === "en") ? texts : undefined;
}

const pad = (value: number) => String(value).padStart(2, "0");
/** The value of a `datetime-local` input for a moment, in the operator's own time zone. */
export function localInput(seconds: number): string {
  const date = new Date(seconds * 1000);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
/** Seconds for a `datetime-local` value, or undefined while it is incomplete. */
export function fromLocalInput(value: string): number | undefined {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(value)) return undefined;
  const time = new Date(value).getTime();
  return Number.isNaN(time) ? undefined : Math.floor(time / 1000);
}
