/* oxlint-disable jsx-a11y/no-noninteractive-tabindex, jsx-a11y/prefer-tag-over-role -- A scrolling area needs a focus stop for the keyboard in every browser, and a named group keeps it from becoming one more landmark. */
import type { ComponentChildren } from "preact";

/** A wide table scrolls inside its card, and can be scrolled with the keyboard. */
export function TableScroll({
  label,
  busy,
  children,
}: {
  label: string;
  busy?: boolean;
  children: ComponentChildren;
}) {
  return (
    <div
      class="table-scroll"
      role="group"
      aria-label={label}
      aria-busy={busy}
      tabIndex={0}
    >
      <table>{children}</table>
    </div>
  );
}
