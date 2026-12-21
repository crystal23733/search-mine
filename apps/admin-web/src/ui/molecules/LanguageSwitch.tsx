import { useAdmin } from "../context";

const LANGUAGES = [
  ["ko", "한국어"],
  ["en", "English"],
] as const;

export function LanguageSwitch() {
  const { locale, selectLocale, t } = useAdmin();
  return (
    <fieldset class="languages" aria-label={t("app.language")}>
      {LANGUAGES.map(([code, name]) => (
        <button
          key={code}
          type="button"
          lang={code}
          aria-pressed={locale === code}
          onClick={() => selectLocale(code)}
        >
          {name}
        </button>
      ))}
    </fieldset>
  );
}
