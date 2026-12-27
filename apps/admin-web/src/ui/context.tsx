import { createContext } from "preact";
import { useContext, useEffect, useState } from "preact/hooks";
import type { AdminApi } from "../services/api";
import type { Clock } from "../services/clock";
import type { Visibility } from "../services/visibility";
import {
  known,
  translate,
  type Locale,
  type MessageKey,
  type Values,
} from "../services/i18n";
import type { Navigation } from "../services/navigation";
import type { Passkeys } from "../services/passkeys";
import type { SessionStore } from "../services/session";

export interface Services {
  api: AdminApi;
  passkeys: Passkeys;
  session: SessionStore;
  navigation: Navigation;
  clock: Clock;
  visibility: Visibility;
  copy(text: string): Promise<void>;
}
export interface AdminContext {
  services: Services;
  locale: Locale;
  selectLocale(locale: Locale): void;
  t(key: MessageKey, values?: Values): string;
  /** Labels a server code, or shows the code itself when this page does not know it yet. */
  label(prefix: string, code: string): string;
}

const Admin = createContext<AdminContext | undefined>(undefined);

export function AdminProvider({
  services,
  locale,
  selectLocale,
  children,
}: Pick<AdminContext, "services" | "locale" | "selectLocale"> & {
  children: preact.ComponentChildren;
}) {
  const value: AdminContext = {
    services,
    locale,
    selectLocale,
    t: (key, values) => translate(locale, key, values),
    label: (prefix, code) => {
      const key = `${prefix}.${code}`;
      return known(key) ? translate(locale, key) : code;
    },
  };
  return <Admin.Provider value={value}>{children}</Admin.Provider>;
}

export function useAdmin(): AdminContext {
  const admin = useContext(Admin);
  if (!admin) throw new Error("AdminProvider is required");
  return admin;
}

interface Observable {
  subscribe(listener: () => void): () => void;
}
/** Renders again whenever the source publishes, including changes made before the effect ran. */
export function useObserved<T>(source: Observable, read: () => T): T {
  const [value, setValue] = useState(read);
  useEffect(() => {
    const update = () => setValue(() => read());
    update();
    return source.subscribe(update);
  }, [source]);
  return value;
}

/** The signed-in session. Pages render only inside it. */
export function useSession() {
  const { services } = useAdmin();
  const state = useObserved(services.session, services.session.state);
  if (state.kind !== "signed-in")
    throw new Error("A signed-in session is required");
  return state.view;
}

/** Server time that moves on its own, for limits that count down on screen. */
export function useNow(every: number): number {
  const { services } = useAdmin();
  const [now, setNow] = useState(services.session.now);
  useEffect(() => {
    const update = () => setNow(services.session.now());
    const stopTicking = services.clock.every(every, update);
    const stopListening = services.session.subscribe(update);
    return () => {
      stopTicking();
      stopListening();
    };
  }, [services, every]);
  return now;
}
