import type { ComponentChildren } from "preact";
import { Notice } from "../atoms/Notice";
import { useAdmin, useObserved } from "../context";
import { Sidebar } from "../organisms/Sidebar";

export function ConsoleLayout({
  path,
  children,
}: {
  path: string;
  children: ComponentChildren;
}) {
  const { services, t } = useAdmin();
  const state = useObserved(services.session, services.session.state);
  return (
    <div class="console">
      <a class="skip-link" href="#content">
        {t("app.skip")}
      </a>
      <Sidebar path={path} />
      <main id="content" class="console__main" tabIndex={-1}>
        {state.kind === "signed-in" && state.stale && (
          <div class="console__stale">
            <Notice tone="warning">{t("app.stale")}</Notice>
          </div>
        )}
        {children}
      </main>
    </div>
  );
}
