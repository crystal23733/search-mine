import type { ComponentChildren } from "preact";
import { useEffect, useRef } from "preact/hooks";
import { useAdmin } from "../context";

/** Moving focus to the heading tells a screen reader that the page changed. */
export function PageLayout({
  title,
  caption,
  action,
  children,
}: {
  title: string;
  caption?: string;
  action?: ComponentChildren;
  children: ComponentChildren;
}) {
  const { t } = useAdmin();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus();
  }, []);
  useEffect(() => {
    document.title = `${title} · ${t("app.title")}`;
  }, [title, t("app.title")]);
  return (
    <>
      <header class="page-head">
        <div>
          <h1 ref={heading} tabIndex={-1}>
            {title}
          </h1>
          {caption && <p class="caption">{caption}</p>}
        </div>
        {action}
      </header>
      <div class="page-body">{children}</div>
    </>
  );
}
