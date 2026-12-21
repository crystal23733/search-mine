import type { ComponentChildren } from "preact";
import { useEffect, useId, useRef } from "preact/hooks";

/** Native modal: the browser keeps focus inside and returns it to the opener. */
export function Dialog({
  title,
  caption,
  icon,
  tone = "default",
  locked = false,
  onClose,
  children,
}: {
  title: string;
  caption?: string;
  icon?: ComponentChildren;
  tone?: "default" | "danger";
  /** While a change is being sent, closing would hide its result. */
  locked?: boolean;
  onClose(): void;
  children: ComponentChildren;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const shown = useRef(false);
  const titleId = useId();
  const captionId = `${titleId}-caption`;
  useEffect(() => {
    const element = dialog.current;
    const opener = document.activeElement;
    element?.showModal();
    shown.current = true;
    return () => {
      shown.current = false;
      element?.close();
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      class={`dialog dialog--${tone}`}
      aria-labelledby={titleId}
      aria-describedby={caption ? captionId : undefined}
      onCancel={(event) => {
        event.preventDefault();
        if (!locked) onClose();
      }}
      onClose={() => {
        // A browser may close it anyway when Escape is pressed again.
        if (!shown.current) return;
        if (locked) dialog.current?.showModal();
        else onClose();
      }}
    >
      <div class="dialog__head">
        {icon && (
          <span class="dialog__icon" aria-hidden="true">
            {icon}
          </span>
        )}
        <div>
          <h2 id={titleId}>{title}</h2>
          {caption && (
            <p id={captionId} class="caption">
              {caption}
            </p>
          )}
        </div>
      </div>
      {children}
    </dialog>
  );
}
