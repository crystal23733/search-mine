import type { ComponentType } from "preact";
import { useEffect, useState } from "preact/hooks";
import { Audit } from "./pages/Audit";
import { Dailies } from "./pages/Dailies";
import { Maintenance } from "./pages/Maintenance";
import { Notices } from "./pages/Notices";
import { Switches } from "./pages/Switches";
import { Dashboard } from "./pages/Dashboard";
import { Jobs } from "./pages/Jobs";
import { Live } from "./pages/Live";
import { Login } from "./pages/Login";
import { Match } from "./pages/Match";
import { Me } from "./pages/Me";
import { Operators } from "./pages/Operators";
import { Player } from "./pages/Player";
import { Players } from "./pages/Players";
import { Reports } from "./pages/Reports";
import { Unavailable } from "./pages/Unavailable";
import { HOME, resolve, type Screen } from "./routes";
import type { Locale } from "./services/i18n";
import { Button } from "./ui/atoms/Button";
import { Notice } from "./ui/atoms/Notice";
import {
  AdminProvider,
  useAdmin,
  useObserved,
  useSession,
  type Services,
} from "./ui/context";
import { ConsoleLayout } from "./ui/templates/ConsoleLayout";
import { SignInLayout } from "./ui/templates/SignInLayout";

const PAGES: Record<Screen, ComponentType<{ id: string }>> = {
  dashboard: Dashboard,
  live: Live,
  notices: Notices,
  maintenance: Maintenance,
  switches: Switches,
  players: Players,
  reports: Reports,
  player: Player,
  match: Match,
  dailies: Dailies,
  jobs: Jobs,
  audit: Audit,
  operators: Operators,
  me: Me,
};

function Console() {
  const { services } = useAdmin();
  const { permissions } = useSession();
  const address = useObserved(
    services.navigation,
    () => services.navigation.current().pathname,
  );
  const path = address === "/" || address === "/login" ? HOME : address;
  const found = resolve(path);
  const Page = found && PAGES[found.screen];
  return (
    <ConsoleLayout path={found?.route.path ?? path}>
      {!found || !Page ? (
        <Unavailable title="app.not_found" />
      ) : permissions.includes(found.route.permission) ? (
        <Page key={path} id={found.id ?? ""} />
      ) : (
        <Unavailable title="app.no_access" hint="app.no_access_hint" />
      )}
    </ConsoleLayout>
  );
}

function Entrance() {
  const { services, t } = useAdmin();
  const state = useObserved(services.session, services.session.state);
  switch (state.kind) {
    case "loading":
      return <output class="waiting">{t("app.loading")}…</output>;
    case "unavailable":
      return (
        <SignInLayout>
          <Notice tone="danger">{t("app.unavailable")}</Notice>
          <p class="caption">{t("app.unavailable_hint")}</p>
          <Button
            variant="primary"
            onClick={() => void services.session.refresh()}
          >
            {t("app.retry")}
          </Button>
        </SignInLayout>
      );
    case "signed-out":
      return <Login ended={state.ended} />;
    case "signed-in":
      return <Console />;
  }
}

export function App({
  services,
  initialLocale,
  onLocale,
}: {
  services: Services;
  initialLocale: Locale;
  onLocale(locale: Locale): void;
}) {
  const [locale, setLocale] = useState(initialLocale);
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);
  return (
    <AdminProvider
      services={services}
      locale={locale}
      selectLocale={(next) => {
        setLocale(next);
        onLocale(next);
      }}
    >
      <Entrance />
    </AdminProvider>
  );
}
