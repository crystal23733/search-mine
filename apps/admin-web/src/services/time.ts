import type { Locale } from "./i18n";

/** Operator records are read next to server logs, so times are 24-hour and show seconds. */
export function dateTime(
  seconds: number,
  locale: Locale,
  timeZone?: string,
): string {
  const parts = new Intl.DateTimeFormat(locale === "ko" ? "ko-KR" : "en-GB", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date(seconds * 1000));
  const part = (type: string) =>
    parts.find((item) => item.type === type)?.value ?? "";
  return `${part("year")}-${part("month")}-${part("day")} ${part("hour")}:${part("minute")}:${part("second")}`;
}
export function clockTime(
  seconds: number,
  locale: Locale,
  timeZone?: string,
): string {
  return dateTime(seconds, locale, timeZone).slice(11);
}
export function zoneName(): string {
  return (
    new Intl.DateTimeFormat("en-GB", { timeZoneName: "short" })
      .formatToParts(new Date())
      .find((item) => item.type === "timeZoneName")?.value ?? "UTC"
  );
}
/** Whole minutes left, rounded up so a running limit never shows zero early. */
export function minutesLeft(until: number, now: number): number {
  return Math.max(0, Math.ceil((until - now) / 60));
}
export function hoursAndMinutes(minutes: number): string {
  return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}`;
}
/** Local midnight of a `YYYY-MM-DD` value, moved by whole days. */
export function dayStart(value: string, offset = 0): number | undefined {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) return undefined;
  const date = new Date(
    Number(match[1]),
    Number(match[2]) - 1,
    Number(match[3]) + offset,
  );
  return Math.floor(date.getTime() / 1000);
}
