import type { ComponentChildren } from "preact";
import { useUi } from "../context";
import { Header } from "../organisms/Header";
import { NavLink } from "../molecules/NavLink";
import { OfflineNotice } from "../organisms/OfflineNotice";
import { ServiceBanner } from "../organisms/ServiceBanner";
export function AppShell({
  children,
  route,
}: {
  children: ComponentChildren;
  route: string;
}) {
  const { t, locale } = useUi();
  return (
    <div class="app-shell">
      <a class="skip-link" href="#main">
        {t("skip")}
      </a>
      <Header />
      <ServiceBanner route={route} />
      <OfflineNotice />
      <main id="main" tabIndex={-1}>
        {children}
      </main>
      <footer>
        <a href={`/${locale}/learn`}>{t("learn.title")}</a>
        <NavLink path="/privacy">{t("privacy")}</NavLink>
        <NavLink path="/terms">{t("terms")}</NavLink>
        <NavLink path="/storage">{t("storage.pageTitle")}</NavLink>
        <NavLink path="/consent">{t("consent")}</NavLink>
      </footer>
    </div>
  );
}
