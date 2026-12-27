import { render } from "preact";
import { App } from "./App";
import type { AdminApi } from "./services/api";
import { systemClock } from "./services/clock";
import { createHttpApi } from "./services/http-api";
import { storedLocale, storeLocale } from "./services/i18n";
import { createNavigation } from "./services/navigation";
import { createPasskeys } from "./services/passkeys";
import { createSession } from "./services/session";
import { documentVisibility } from "./services/visibility";
import "@fontsource/ibm-plex-sans-kr/400.css";
import "@fontsource/ibm-plex-sans-kr/600.css";
import "@fontsource/ibm-plex-sans-kr/700.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "@fontsource/jetbrains-mono/latin-600.css";
import "@liar/design-tokens/operator.css";
import "./styles.css";

const session = createSession((): AdminApi => api, systemClock);
const api = createHttpApi({ onSignedOut: session.refused });
const root = document.getElementById("app");
if (!root) throw new Error("Application root is missing");

const visibility = documentVisibility(document);
void session.refresh();
visibility.subscribe(() => {
  // Coming back to the tab is the moment to learn that the session has ended.
  if (visibility.visible()) session.check();
});
render(
  <App
    services={{
      api,
      session,
      clock: systemClock,
      visibility,
      navigation: createNavigation(window),
      passkeys: createPasskeys(window),
      copy: (text) => navigator.clipboard.writeText(text),
    }}
    initialLocale={storedLocale(() => window.localStorage)}
    onLocale={(locale) => storeLocale(() => window.localStorage, locale)}
  />,
  root,
);
