/* oxlint-disable jsx-a11y/prefer-tag-over-role -- A figure and its name are read as one named unit; fieldset would announce a form that is not there. */
import type { ComponentChildren } from "preact";

/** One figure with its name; a missing figure is shown as missing, never as zero. */
export function Tile({
  label,
  value,
  detail,
  tone,
}: {
  label: string;
  value: ComponentChildren;
  detail?: ComponentChildren;
  tone?: "good" | "warning" | "danger";
}) {
  return (
    <div
      class={`tile ${tone ? `tile--${tone}` : ""}`}
      role="group"
      aria-label={label}
    >
      <span class="tile__label" aria-hidden="true">
        {label}
      </span>
      <strong class="tile__value">{value}</strong>
      {detail !== undefined && (
        <span class="tile__detail caption">{detail}</span>
      )}
    </div>
  );
}
