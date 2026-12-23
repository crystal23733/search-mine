import { useId, useState } from "preact/hooks";
import {
  BODY_LIMIT,
  bodyFits,
  type Draft,
  fromLocalInput,
  LOCALE_NAMES,
  localInput,
  NOTICE_LOCALES,
  type NoticeLocale,
  TITLE_LIMIT,
  textLength,
  titleFits,
  written,
} from "../../services/notices";
import { zoneName } from "../../services/time";
import { Field } from "../atoms/Field";
import { useAdmin } from "../context";

/**
 * The texts of a notice in the game's eight languages, one language at a time. English is
 * required; a language left empty falls back to English for its players. The preview draws
 * the text as text: links and markup never become anything else.
 */
export function NoticeEditor({
  draft,
  onChange,
}: {
  draft: Draft;
  onChange(draft: Draft): void;
}) {
  const { t } = useAdmin();
  const [locale, setLocale] = useState<NoticeLocale>("en");
  const text = draft[locale];
  const languagesId = useId();
  const change = (part: "title" | "body", value: string) =>
    onChange({ ...draft, [locale]: { ...text, [part]: value } });
  const titleLength = textLength(text.title);
  const bodyLength = textLength(text.body);
  const titleOk = titleLength === 0 || titleFits(text.title);
  const bodyOk = bodyLength === 0 || bodyFits(text.body);
  return (
    <>
      <fieldset class="choice-group" aria-labelledby={languagesId}>
        <legend id={languagesId}>{t("editor.languages")}</legend>
        <div class="choice-chips">
          {NOTICE_LOCALES.map((code) => (
            <label key={code} class="choice-chip">
              <input
                type="radio"
                name="notice-locale"
                checked={locale === code}
                onChange={() => setLocale(code)}
              />
              <span lang={code}>{LOCALE_NAMES[code]}</span>
              {code === "en" ? (
                <span class="badge badge--owner">{t("editor.required")}</span>
              ) : (
                written(draft[code]) && (
                  <span class="badge badge--plain">{t("editor.written")}</span>
                )
              )}
            </label>
          ))}
        </div>
      </fieldset>
      <Field label={t("editor.title")}>
        {(control) => (
          <>
            <input
              {...control}
              lang={locale}
              autocomplete="off"
              value={text.title}
              aria-invalid={!titleOk}
              onInput={(event) => change("title", event.currentTarget.value)}
            />
            <span
              class={`memo-count caption mono ${titleOk ? "" : "memo-count--over"}`}
              aria-live="polite"
            >
              {t("editor.count", { count: titleLength, limit: TITLE_LIMIT })}
            </span>
          </>
        )}
      </Field>
      <Field label={t("editor.body")} hint={t("editor.body_hint")}>
        {(control) => (
          <>
            <textarea
              {...control}
              lang={locale}
              rows={4}
              value={text.body}
              aria-invalid={!bodyOk}
              onInput={(event) => change("body", event.currentTarget.value)}
            />
            <span
              class={`memo-count caption mono ${bodyOk ? "" : "memo-count--over"}`}
              aria-live="polite"
            >
              {t("editor.count", { count: bodyLength, limit: BODY_LIMIT })}
            </span>
          </>
        )}
      </Field>
      <section class="notice-preview" aria-label={t("editor.preview")}>
        <span class="caption">{t("editor.preview")}</span>
        {written(text) ? (
          <div lang={locale}>
            <strong>{text.title.trim()}</strong>
            <p>{text.body.trim()}</p>
          </div>
        ) : (
          <p class="caption">{t("editor.empty_preview")}</p>
        )}
      </section>
    </>
  );
}

export type Start = { now: true } | { now: false; value: string };

/** When something starts and ends, in the operator's own time zone. */
export function TimeFields({
  start,
  end,
  onStart,
  onEnd,
  problem,
}: {
  start: Start;
  end: string;
  onStart(start: Start): void;
  onEnd(value: string): void;
  /** Said once both times are there and they do not fit. */
  problem?: string;
}) {
  const { services, t } = useAdmin();
  const startsId = useId();
  return (
    <>
      <fieldset class="choice-group" aria-labelledby={startsId}>
        <legend id={startsId}>{t("time.start")}</legend>
        <div class="choice-chips">
          <label class="choice-chip">
            <input
              type="radio"
              name="notice-start"
              checked={start.now}
              onChange={() => onStart({ now: true })}
            />
            <span>{t("time.now")}</span>
          </label>
          <label class="choice-chip">
            <input
              type="radio"
              name="notice-start"
              checked={!start.now}
              onChange={() =>
                onStart({
                  now: false,
                  value: localInput(services.session.now() + 600),
                })
              }
            />
            <span>{t("time.at")}</span>
          </label>
        </div>
      </fieldset>
      {!start.now && (
        <Field label={t("time.starts_at")}>
          {(control) => (
            <input
              {...control}
              type="datetime-local"
              value={start.value}
              onInput={(event) =>
                onStart({ now: false, value: event.currentTarget.value })
              }
            />
          )}
        </Field>
      )}
      <Field
        label={t("time.ends_at")}
        hint={t("time.zone", { zone: zoneName() })}
      >
        {(control) => (
          <input
            {...control}
            type="datetime-local"
            value={end}
            onInput={(event) => onEnd(event.currentTarget.value)}
          />
        )}
      </Field>
      {problem && <output class="field-problem">{problem}</output>}
    </>
  );
}

/** Seconds for the chosen start, `now` standing for the moment given. */
export function startSeconds(start: Start, now: number): number | undefined {
  return start.now ? now : fromLocalInput(start.value);
}
