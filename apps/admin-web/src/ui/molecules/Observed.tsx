import type { LiveStatus } from "@liar/admin-protocol";
import { clockTime } from "../../services/time";
import { useAdmin, useNow } from "../context";

/** Seconds after which a live figure is called late rather than recent. */
export const LATE_AFTER = 30;

/** When the game server's figures were taken, in server time, counting up between reads. */
export function Observed({ live }: { live: LiveStatus }) {
  const { t, locale } = useAdmin();
  const now = useNow(1_000);
  if (live.state === "unavailable" || live.observed_at === null)
    return (
      <p class="observed observed--down">
        <span class="observed__dot" aria-hidden="true" />
        {live.observed_at === null
          ? t("live.never_observed")
          : t("live.down_since", {
              time: clockTime(live.observed_at, locale),
            })}
      </p>
    );
  const seconds = Math.max(0, now - live.observed_at);
  const late = seconds >= LATE_AFTER;
  return (
    <p class={`observed ${late ? "observed--late" : "observed--ok"}`}>
      <span class="observed__dot" aria-hidden="true" />
      {t(late ? "live.observed_late" : "live.observed", {
        time: clockTime(live.observed_at, locale),
        seconds,
      })}
    </p>
  );
}
