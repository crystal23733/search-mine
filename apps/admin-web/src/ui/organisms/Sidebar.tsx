import { useState } from "preact/hooks";
import { MENU } from "../../routes";
import { hoursAndMinutes, minutesLeft } from "../../services/time";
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

export function Sidebar({ path }: { path: string }) {
  const { services, t } = useAdmin();
  const session = useSession();
  const [open, setOpen] = useState(false);
  const groups = MENU.map((group) => ({
    ...group,
    routes: group.routes.filter((route) =>
      session.permissions.includes(route.permission),
    ),
  })).filter((group) => group.routes.length > 0);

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
                    <a
                      href={route.path}
                      aria-current={path === route.path ? "page" : undefined}
                      onClick={(event) => {
                        if (
                          event.metaKey ||
                          event.ctrlKey ||
                          event.shiftKey ||
                          event.button
                        )
                          return;
                        event.preventDefault();
                        setOpen(false);
                        services.navigation.go(route.path);
                      }}
                    >
                      {t(route.label)}
                    </a>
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
