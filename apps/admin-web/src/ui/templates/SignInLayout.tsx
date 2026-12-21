import type { Environment } from "@liar/admin-protocol";
import type { ComponentChildren } from "preact";
import { useAdmin } from "../context";
import { EnvironmentBadge } from "../atoms/Badge";
import { Brand } from "../molecules/Brand";
import { LanguageSwitch } from "../molecules/LanguageSwitch";

export function SignInLayout({
  environment,
  children,
}: {
  environment?: Environment;
  children: ComponentChildren;
}) {
  const { t } = useAdmin();
  return (
    <div class="sign-in">
      <header class="sign-in__head">
        <Brand />
        <div class="sign-in__tools">
          <LanguageSwitch />
          {environment && <EnvironmentBadge environment={environment} />}
        </div>
      </header>
      <main class="sign-in__main">
        <div class="sign-in__column">
          <div class="sign-in__card">{children}</div>
          <div class="sign-in__notes">
            <span>{t("login.note_separate")}</span>
            <span class="mono">{t("login.note_limits")}</span>
            <span>{t("login.note_audit")}</span>
          </div>
        </div>
      </main>
    </div>
  );
}
