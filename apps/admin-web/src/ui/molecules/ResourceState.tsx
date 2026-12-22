import type { AdminErrorCode } from "@liar/admin-protocol";
import type { MessageKey } from "../../services/i18n";
import { Button } from "../atoms/Button";
import { Notice } from "../atoms/Notice";
import { useAdmin } from "../context";
import type { Resource } from "../useResource";

/** Shows loading and failure, so a missing list never looks like an empty one. */
export function ResourceState<T>({
  resource,
  reload,
  messages = {},
}: {
  resource: Resource<T>;
  reload(): void;
  /** Words for a refusal that means something particular on this screen. */
  messages?: Partial<Record<AdminErrorCode, MessageKey>>;
}) {
  const { t } = useAdmin();
  if (resource.kind === "failed")
    return (
      <div class="resource-state">
        <Notice tone="danger">
          {t(messages[resource.code] ?? `error.${resource.code}`)}
        </Notice>
        <Button onClick={reload}>{t("app.retry")}</Button>
      </div>
    );
  if (resource.kind === "loading" && !resource.value)
    return <output class="resource-state caption">{t("app.loading")}…</output>;
  return null;
}
