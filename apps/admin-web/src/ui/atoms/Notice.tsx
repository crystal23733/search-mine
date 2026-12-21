import type { ComponentChildren } from "preact";
import { Icon } from "./Icon";

/** Problems interrupt a screen reader; news waits for a pause. */
export function Notice({
  tone,
  children,
}: {
  tone: "danger" | "warning" | "success";
  children: ComponentChildren;
}) {
  return (
    <div
      class={`notice notice--${tone}`}
      role={tone === "danger" ? "alert" : "status"}
    >
      <Icon
        name={
          tone === "success" ? "check" : tone === "danger" ? "warning" : "info"
        }
      />
      <span>{children}</span>
    </div>
  );
}
