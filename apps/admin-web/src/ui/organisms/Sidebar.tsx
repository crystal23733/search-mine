import type { ReportSummary } from "@liar/admin-protocol";
import { useEffect, useRef, useState } from "preact/hooks";
import { MENU } from "../../routes";
import { count } from "../../services/format";
import { hoursAndMinutes, minutesLeft } from "../../services/time";
import { AppLink } from "../atoms/AppLink";
import { EnvironmentBadge, NetworkBadge } from "../atoms/Badge";
import { Button } from "../atoms/Button";
import { Icon } from "../atoms/Icon";
import { useAdmin, useNow, useSession } from "../context";
import { Brand } from "../molecules/Brand";
import { LanguageSwitch } from "../molecules/LanguageSwitch";
import { useTask } from "../useTask";

function OperatorCard() {
  const { services, t } = useAdmin();
  const session = useSession();
  const now = useNow(15_000);
  const { busy, problem, run } = useTask();
  return (
    <section class="operator-card" aria-label={session.display_name}>
      <div class="operator-card__who">
        <span class="avatar" aria-hidden="true">
          {[...session.display_name].slice(0, 2).join("").toUpperCase()}
        </span>
        <div>
          <span class="operator-card__name">{session.display_name}</span>
          <span class={`mono role-text role-text--${session.role}`}>
            {session.role}
          </span>
        </div>
      </div>
      <span class="caption">
        {t("session.remaining", {
          idle: minutesLeft(session.idle_expires_at, now),
          absolute: hoursAndMinutes(
            minutesLeft(session.absolute_expires_at, now),
          ),
        })}
      </span>
      {problem && (
        <span class="operator-card__problem" role="alert">
          {t("session.sign_out_failed")}
        </span>
      )}
      <Button
        disabled={busy}
        onClick={() => void run(services.session.signOut)}
      >
        {t("session.sign_out")}
      </Button>
    </section>
  );
}

/** The badge is a hint, not a page: it is read in the background so it never extends the idle limit. */
const BADGE_EVERY = 60_000;

function useOpenReports(enabled: boolean): ReportSummary | undefined {
  const { services } = useAdmin();
  const [summary, setSummary] = useState<ReportSummary>();
  const latest = useRef(0);
  useEffect(() => {
    if (!enabled) return;
    const read = async () => {
      const request = ++latest.current;
      try {
        const value = await services.api.reportSummary(true);
        if (request === latest.current) setSummary(value);
      } catch {
        // A failed read or a recovery hides the badge rather than showing an old count.
        if (request === latest.current) setSummary(undefined);
      }
    };
    void read();
    const stop = services.clock.every(BADGE_EVERY, () => void read());
    return () => {
      latest.current += 1;
      stop();
    };
  }, [services, enabled]);
  return enabled ? summary : undefined;
}

function MenuBadge({ summary }: { summary?: ReportSummary }) {
  const { t, locale } = useAdmin();
  if (!summary || summary.open === 0) return null;
  const open = count(summary.open, locale);
  return (
    <>
      <span
        class={`menu-badge ${summary.overdue > 0 ? "menu-badge--danger" : ""}`}
        aria-hidden="true"
      >
        {open}
      </span>
      {/* Some browsers join a name's parts without a space, so the spoken part brings one. */}
      <span class="visually-hidden">
        {" "}
        {summary.overdue > 0
          ? t("nav.reports_badge_overdue", {
              open,
              overdue: count(summary.overdue, locale),
            })
          : t("nav.reports_badge", { open })}
      </span>
    </>
  );
}

export function Sidebar({ path }: { path: string }) {
  const { t } = useAdmin();
  const session = useSession();
  const [open, setOpen] = useState(false);
  const groups = MENU.map((group) => ({
    ...group,
    routes: group.routes.filter((route) =>
      session.permissions.includes(route.permission),
    ),
  })).filter((group) => group.routes.length > 0);
  const counted = groups.some((group) =>
    group.routes.some((route) => route.badge === "open_reports"),
  );
  const reports = useOpenReports(counted);

  return (
    <div class="sidebar">
      <div class="sidebar__head">
        <Brand size={26} />
        <Button
          class="sidebar__toggle"
          aria-expanded={open}
          aria-controls="operator-menu"
          onClick={() => setOpen(!open)}
        >
          <Icon name="menu" />
          {t("nav.open")}
        </Button>
        <div class="sidebar__badges">
          <EnvironmentBadge environment={session.environment} />
          <NetworkBadge environment={session.environment} />
        </div>
      </div>
      <div
        id="operator-menu"
        class={`sidebar__menu ${open ? "sidebar__menu--open" : ""}`}
      >
        <nav aria-label={t("nav.label")}>
          {groups.map((group) => (
            <div key={group.label} class="menu-group">
              <span class="menu-group__label" id={`menu-${group.label}`}>
                {t(group.label)}
              </span>
              <ul aria-labelledby={`menu-${group.label}`}>
                {group.routes.map((route) => (
                  <li key={route.path}>
                    <AppLink
                      href={route.path}
                      aria-current={path === route.path ? "page" : undefined}
                      onFollow={() => setOpen(false)}
                    >
                      {t(route.label)}
                      {route.badge === "open_reports" && (
                        <MenuBadge summary={reports} />
                      )}
                    </AppLink>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
        <OperatorCard />
        <LanguageSwitch />
      </div>
    </div>
  );
}
