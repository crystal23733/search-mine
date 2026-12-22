import type { ComponentChildren } from "preact";
export function MatchLayout({
  children,
  summary,
  guide,
  action,
}: {
  children: ComponentChildren;
  summary: ComponentChildren;
  guide?: ComponentChildren;
  action?: ComponentChildren;
}) {
  return (
    <div
      class={`match-layout ${guide ? "match-layout--guided" : ""} ${action ? "match-layout--combat" : ""}`}
    >
      {guide && <div class="match-guide">{guide}</div>}
      {action && <div class="match-action">{action}</div>}
      <div class="match-board">{children}</div>
      <aside class="match-summary">{summary}</aside>
    </div>
  );
}
