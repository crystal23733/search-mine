import { useEffect, useLayoutEffect, useState } from "preact/hooks";
import { applyDocumentHead } from "./services/seo/head";
import { documentMetadata } from "./services/seo/document";
import { Ui } from "./ui/context";
import { AppShell } from "./ui/templates/AppShell";
import { HomePage } from "./pages/HomePage";
import { LatestResultPage } from "./pages/LatestResultPage";
import { MyInfoPage } from "./pages/MyInfoPage";
import { SettingsPage } from "./pages/SettingsPage";
import { PolicyPage } from "./pages/PolicyPage";
import { ConsentPage } from "./pages/ConsentPage";
import { StoragePage } from "./pages/StoragePage";
import { TutorialGuidePage } from "./pages/TutorialGuidePage";
import { RulesPage } from "./pages/RulesPage";
import { documentRoute, documentStatus } from "./services/document-route";
import { StatusPage } from "./pages/StatusPage";
import { LoginPage } from "./pages/LoginPage";
import { OnboardingPage } from "./pages/OnboardingPage";
import { RoomsPage } from "./pages/RoomsPage";
import { GameRoute } from "./pages/GameRoute";
import { chooseLocale } from "./services/locale";
import type { AppServices } from "./services/ports";
export function App({ services }: { services: AppServices }) {
  useEffect(() => {
    void services.auth.refresh();
  }, [services]);
  const [url, setUrl] = useState(services.navigation.current());
  const [preferences, setPreferences] = useState(services.preferences.read());
  const requestedLocale = chooseLocale(url.pathname, preferences.locale, []);
  const [locale, setLocale] = useState(requestedLocale);
  // Subscribed as soon as the first screen is drawn. A change made before that (a language
  // chosen at once) has no listener yet, so the current values are read once more here.
  useLayoutEffect(() => {
    const stop = services.navigation.subscribe(() =>
      setUrl(services.navigation.current()),
    );
    const now = services.navigation.current();
    setUrl((shown) => (shown.href === now.href ? shown : now));
    return stop;
  }, [services]);
  useLayoutEffect(() => {
    const stop = services.preferences.subscribe(() =>
      setPreferences(services.preferences.read()),
    );
    const now = services.preferences.read();
    setPreferences((shown) =>
      (Object.keys({ ...shown, ...now }) as (keyof typeof now)[]).every(
        (key) => shown[key] === now[key],
      )
        ? shown
        : now,
    );
    return stop;
  }, [services]);
  useEffect(() => {
    let current = true;
    void services.i18n
      .load(requestedLocale)
      .then(() => {
        if (current) setLocale(requestedLocale);
      })
      .catch(() => {
        if (current) setLocale("en");
      });
    return () => {
      current = false;
    };
  }, [services, requestedLocale]);
  // Notices come in the screen language, so a new language asks again.
  useEffect(() => services.service.locale(locale), [services, locale]);
  useEffect(() => {
    document.documentElement.dataset.contrast = preferences.contrast;
    document.documentElement.dataset.motion = preferences.motion;
    document.documentElement.style.setProperty(
      "--board-scale",
      String(preferences.zoom),
    );
  }, [preferences]);
  const route = documentRoute(url.pathname);
  useLayoutEffect(
    () =>
      applyDocumentHead(
        document,
        documentMetadata(
          url,
          locale,
          services.i18n,
          services.publicSiteOrigin,
          import.meta.env.VITE_POLICY_READY === "true",
        ),
      ),
    [url, locale, services],
  );
  useEffect(() => {
    const changed = () => setUrl(services.navigation.current());
    window.addEventListener("hashchange", changed);
    return () => window.removeEventListener("hashchange", changed);
  }, [services]);
  useEffect(() => {
    if (
      services.learning.read() === "new" &&
      ["/", "/practice", "/friends", "/daily", "/queue"].includes(route)
    )
      services.navigation.go("/tutorial", { return: route });
  }, [services, route]);
  const page =
    route === "/practice" ||
    route === "/tutorial" ||
    route === "/daily" ||
    route === "/daily/rankings" ||
    route === "/daily/official" ||
    route === "/queue" ||
    route === "/friends" ? (
      <GameRoute
        route={
          route === "/friends"
            ? "friends"
            : route === "/daily/official"
              ? "official"
              : route === "/daily/rankings"
                ? "rankings"
                : route === "/queue"
                  ? "queue"
                  : route === "/practice"
                    ? "practice"
                    : route === "/daily"
                      ? "daily"
                      : "tutorial"
        }
      />
    ) : route === "/" ? (
      <HomePage />
    ) : route === "/rooms" ? (
      <RoomsPage />
    ) : route === "/results" ? (
      <LatestResultPage />
    ) : ["/me", "/me/history", "/me/account", "/me/privacy"].includes(route) ? (
      <MyInfoPage
        section={
          route === "/me/history"
            ? "history"
            : route === "/me/account"
              ? "account"
              : route === "/me/privacy"
                ? "privacy"
                : "overview"
        }
      />
    ) : route === "/settings" ? (
      <SettingsPage />
    ) : route === "/privacy" || route === "/terms" ? (
      <PolicyPage kind={route === "/privacy" ? "privacy" : "terms"} />
    ) : route === "/consent" ? (
      <ConsentPage />
    ) : route === "/storage" ? (
      <StoragePage />
    ) : route === "/login" ? (
      <LoginPage />
    ) : route === "/onboarding" ? (
      <OnboardingPage />
    ) : route === "/learn" ? (
      <TutorialGuidePage />
    ) : route === "/rules" ? (
      <RulesPage />
    ) : (
      <StatusPage status={documentStatus(url.pathname) === 403 ? 403 : 404} />
    );
  return (
    <Ui.Provider
      value={{
        locale,
        preferences,
        services,
        t: (key, data) => services.i18n.t(locale, key, data),
        selectLocale: (language) => {
          services.preferences.update({ locale: language });
          services.navigation.locale(language);
        },
      }}
    >
      <AppShell route={route}>{page}</AppShell>
    </Ui.Provider>
  );
}
