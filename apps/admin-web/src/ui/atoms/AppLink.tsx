import type { ComponentChildren } from "preact";
import { useAdmin } from "../context";

/** Moves within the console without reloading; a modified click still opens a new tab. */
export function AppLink({
  href,
  class: className,
  onFollow,
  children,
  ...rest
}: {
  href: string;
  class?: string;
  onFollow?(): void;
  "aria-current"?: "page";
  children: ComponentChildren;
}) {
  const { services } = useAdmin();
  return (
    <a
      href={href}
      class={className}
      {...rest}
      onClick={(event) => {
        if (
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey ||
          event.button
        )
          return;
        event.preventDefault();
        onFollow?.();
        services.navigation.go(href);
      }}
    >
      {children}
    </a>
  );
}
