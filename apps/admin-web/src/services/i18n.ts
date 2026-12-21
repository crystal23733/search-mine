import en from "../locales/en.json";
import ko from "../locales/ko.json";

export type Locale = "ko" | "en";
export type MessageKey = keyof typeof ko;
export type Values = Record<string, string | number>;

const MESSAGES: Record<Locale, Record<MessageKey, string>> = { ko, en };
const STORED = "liar-admin.locale";

export function translate(
  locale: Locale,
  key: MessageKey,
  values: Values = {},
): string {
  return MESSAGES[locale][key].replace(/\{\{(\w+)\}\}/g, (_, name: string) =>
    String(values[name] ?? ""),
  );
}
/** For codes that come from the server, which may be newer than this page. */
export function known(key: string): key is MessageKey {
  return Object.hasOwn(ko, key);
}

/**
 * Operators work in Korean unless they chose English on this device. Reading the storage
 * itself can throw when the browser blocks it.
 */
export function storedLocale(storage: () => Storage): Locale {
  try {
    return storage().getItem(STORED) === "en" ? "en" : "ko";
  } catch {
    return "ko";
  }
}
export function storeLocale(storage: () => Storage, locale: Locale): void {
  try {
    storage().setItem(STORED, locale);
  } catch {
    /* The choice then lasts until the page is closed. */
  }
}
