import type { AdminErrorCode } from "@liar/admin-protocol";
import type { ComponentChildren } from "preact";
import type { MessageKey } from "../../services/i18n";
import { Notice } from "../atoms/Notice";
import { useAdmin } from "../context";
import type { Resource } from "../useResource";
import { ResourceState } from "./ResourceState";

/**
 * A screen's data once it is there. After a failed refresh the last value stays, marked as
 * the last state seen; before any value, the failure itself is shown.
 */
export function Loaded<T>({
  resource,
  reload,
  messages,
  children,
}: {
  resource: Resource<T>;
  reload(): void;
  messages?: Partial<Record<AdminErrorCode, MessageKey>>;
  children(value: T): ComponentChildren;
}) {
  const { t } = useAdmin();
  if (resource.value === undefined)
    return (
      <ResourceState resource={resource} reload={reload} messages={messages} />
    );
  return (
    <>
      {resource.kind === "failed" && (
        <Notice tone="warning">{t("app.stale")}</Notice>
      )}
      {children(resource.value)}
    </>
  );
}
