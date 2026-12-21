import { clockTime } from "../../services/time";
import { Button } from "../atoms/Button";
import { Icon } from "../atoms/Icon";
import { useAdmin, useNow, useSession } from "../context";
import { useTask } from "../useTask";

/** Whether the last passkey check still covers a sensitive action. */
export function useReauthenticated(): boolean {
  const { reauth_until } = useSession();
  const now = useNow(1_000);
  return reauth_until !== null && now < reauth_until;
}

export function ReauthPanel() {
  const { services, t, locale } = useAdmin();
  const { reauth_until } = useSession();
  const confirmed = useReauthenticated();
  const task = useTask();

  async function reauthenticate() {
    const options = await services.api.reauthOptions();
    await services.api.reauthenticate(await services.passkeys.get(options));
    await services.session.refresh();
  }

  if (confirmed && reauth_until !== null)
    return (
      <output class="reauth reauth--done">
        <Icon name="check" />
        <strong>{t("reauth.done")}</strong>
        <span class="mono caption">
          {t("reauth.valid_until", { time: clockTime(reauth_until, locale) })}
        </span>
      </output>
    );
  return (
    <div class="reauth">
      <div>
        <strong>{t("reauth.needed")}</strong>
        <span class="caption">{t("reauth.needed_hint")}</span>
        {task.problem && (
          <span class="reauth__problem" role="alert">
            {task.problem}
          </span>
        )}
      </div>
      <Button
        variant="primary"
        disabled={task.busy}
        onClick={() => void task.run(reauthenticate)}
      >
        <Icon name="key" />
        {t("reauth.action")}
      </Button>
    </div>
  );
}
