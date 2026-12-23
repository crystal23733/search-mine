import { endText } from "../../services/restriction";
import { maintenanceAt, noticesAt } from "../../services/service-status";
import { useUi } from "../context";
import { useServiceStatus } from "../useServiceStatus";
import { useSnapshot } from "../useSnapshot";

/** Home, room list, daily, rules, my info, results and waiting; never practice or tutorial. */
const ROUTES = new Set([
  "/",
  "/rooms",
  "/daily",
  "/daily/rankings",
  "/daily/official",
  "/rules",
  "/me",
  "/me/history",
  "/me/account",
  "/me/privacy",
  "/results",
  "/queue",
  "/friends",
]);

/**
 * Notices the game server publishes, and the maintenance window in the player's language.
 * The operator's words are drawn as text only; a game in progress hides the banner.
 */
export function ServiceBanner({ route }: { route: string }) {
  const { t, locale, services } = useUi();
  const { state, now } = useServiceStatus();
  const playing = useSnapshot(services.play);
  if (!ROUTES.has(route) || playing) return null;
  const notices = noticesAt(state, now);
  const window = maintenanceAt(state, now);
  if (!notices.length && !window) return null;
  return (
    <section class="service-banner" aria-label={t("service.title")}>
      {window && (
        <p class="service-banner__maintenance">
          {window.active
            ? t("service.maintenanceActive", {
                end: endText(locale, window.ends_at)!,
              })
            : t("service.maintenanceScheduled", {
                start: endText(locale, window.starts_at)!,
                end: endText(locale, window.ends_at)!,
              })}
        </p>
      )}
      {notices.map((notice) => (
        <details
          key={notice.id}
          class={`service-notice service-notice--${notice.kind}`}
          lang={notice.locale}
        >
          <summary>
            <span class="service-notice__kind" lang={locale}>
              {t(`service.kind.${notice.kind}`)}
            </span>
            <span class="service-notice__title">{notice.title}</span>
          </summary>
          <p>{notice.body}</p>
        </details>
      ))}
    </section>
  );
}
