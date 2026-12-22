import type { Locale } from "./i18n";

const NO_VALUE = "—";
export { NO_VALUE };

export function count(value: number, locale: Locale): string {
  return value.toLocaleString(locale === "ko" ? "ko-KR" : "en-US");
}
/** Minutes and seconds, as a match clock shows them. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(whole / 60)).padStart(2, "0")}:${String(whole % 60).padStart(2, "0")}`;
}
/** A daily record to the millisecond, as the game ranks it. */
export function recordTime(milliseconds: number): string {
  const whole = Math.max(0, Math.floor(milliseconds));
  const seconds = Math.floor(whole / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}.${String(whole % 1000).padStart(3, "0")}`;
}
/** One decimal place, without a trailing zero; no answer for an empty sample. */
export function percent(part: number, whole: number): string {
  if (whole <= 0) return NO_VALUE;
  return `${Number(((part / whole) * 100).toFixed(1))}%`;
}
/** Long identifiers are shortened on screen; the full value stays in the title. */
export function short(id: string, length = 8): string {
  return id.length > length ? `${id.slice(0, length)}…` : id;
}
