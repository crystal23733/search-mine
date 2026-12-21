import type { MessageKey } from "../services/i18n";
import { HOME } from "../routes";
import { Button } from "../ui/atoms/Button";
import { useAdmin } from "../ui/context";
import { PageLayout } from "../ui/templates/PageLayout";

/** A signed-in address without a screen behind it: unknown, or not for this role. */
export function Unavailable({
  title,
  hint,
}: {
  title: MessageKey;
  hint?: MessageKey;
}) {
  const { services, t } = useAdmin();
  return (
    <PageLayout title={t(title)} caption={hint && t(hint)}>
      <div>
        <Button onClick={() => services.navigation.go(HOME)}>
          {t("app.to_me")}
        </Button>
      </div>
    </PageLayout>
  );
}
