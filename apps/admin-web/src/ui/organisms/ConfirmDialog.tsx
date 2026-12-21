import type { ComponentChildren } from "preact";
import { useEffect } from "preact/hooks";
import { AdminFailure } from "../../services/api";
import { Button } from "../atoms/Button";
import { Dialog } from "../atoms/Dialog";
import { Icon } from "../atoms/Icon";
import { Notice } from "../atoms/Notice";
import { useAdmin } from "../context";
import { Facts, type Fact } from "../molecules/Facts";
import { useTask } from "../useTask";
import { ReauthPanel, useReauthenticated } from "./ReauthPanel";

/** A sensitive change: what it affects, a recent passkey check, then one explicit button. */
export function ConfirmDialog({
  title,
  caption,
  tone = "default",
  facts = [],
  warning,
  confirm,
  ready = true,
  onConfirm,
  onClose,
  onFailed,
  children,
}: {
  title: string;
  caption: string;
  tone?: "default" | "danger";
  facts?: Fact[];
  warning?: string;
  confirm: string;
  /** False while the fields in `children` are incomplete. */
  ready?: boolean;
  onConfirm(): Promise<void>;
  onClose(): void;
  /** The change was refused, so what the page shows may be out of date. */
  onFailed?(): void;
  children?: ComponentChildren;
}) {
  const { services, t } = useAdmin();
  const confirmed = useReauthenticated();
  const task = useTask();
  const { setProblem } = task;
  // A refusal that asked for this check is answered once it succeeds.
  useEffect(() => {
    if (confirmed) setProblem("");
  }, [confirmed]);

  async function submit() {
    const error = await task.run(onConfirm);
    if (!(error instanceof AdminFailure)) return;
    // The server's clock decides; asking again shows the passkey step when it is needed.
    if (error.code === "reauth_required") await services.session.refresh();
    else onFailed?.();
  }

  return (
    <Dialog
      title={title}
      caption={caption}
      tone={tone}
      icon={<Icon name={tone === "danger" ? "warning" : "key"} size={20} />}
      locked={task.busy}
      onClose={onClose}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (confirmed && ready) void submit();
        }}
      >
        <div class="dialog__body">
          {facts.length > 0 && <Facts items={facts} />}
          {children}
          <ReauthPanel />
          {task.problem && <Notice tone="danger">{task.problem}</Notice>}
        </div>
        {warning && (
          <p class="dialog__warning">
            <Icon name="info" />
            <span>{warning}</span>
          </p>
        )}
        <div class="dialog__actions">
          <Button disabled={task.busy} onClick={onClose}>
            {t("app.cancel")}
          </Button>
          <Button
            type="submit"
            variant={tone === "danger" ? "danger" : "primary"}
            disabled={!confirmed || !ready || task.busy}
          >
            {confirm}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
