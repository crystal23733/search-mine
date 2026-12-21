import type { OwnSessionView, PasskeyView } from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { dateTime } from "../services/time";
import { Button } from "../ui/atoms/Button";
import { Field } from "../ui/atoms/Field";
import { Notice } from "../ui/atoms/Notice";
import { RoleBadge } from "../ui/atoms/Badge";
import { useAdmin, useSession } from "../ui/context";
import { Facts } from "../ui/molecules/Facts";
import { ResourceState } from "../ui/molecules/ResourceState";
import { TableScroll } from "../ui/molecules/TableScroll";
import { ConfirmDialog } from "../ui/organisms/ConfirmDialog";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";
import { useTask } from "../ui/useTask";

const MAX_PASSKEYS = 5;

function AddPasskeyDialog({
  onClose,
  onDone,
}: {
  onClose(): void;
  onDone(): void;
}) {
  const { services, t } = useAdmin();
  const [label, setLabel] = useState("");
  return (
    <ConfirmDialog
      title={t("me.passkey_add")}
      caption={t("me.passkey_add_caption")}
      confirm={t("me.passkey_add")}
      ready={label.trim().length > 0}
      onClose={onClose}
      onConfirm={async () => {
        const options = await services.api.passkeyOptions();
        const credential = await services.passkeys.create(options);
        await services.api.addPasskey({ label, credential });
        onDone();
      }}
    >
      <Field label={t("enroll.device")} hint={t("enroll.device_hint")}>
        {(control) => (
          <input
            {...control}
            value={label}
            maxLength={64}
            autocomplete="off"
            onInput={(event) => setLabel(event.currentTarget.value)}
          />
        )}
      </Field>
    </ConfirmDialog>
  );
}

function Passkeys() {
  const { services, t, locale } = useAdmin();
  const [passkeys, reload] = useResource(services.api.passkeys);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<PasskeyView>();
  const items = passkeys.value;
  const refresh = () => void reload();
  return (
    <section class="card" aria-labelledby="passkeys-title">
      <div class="card__head">
        <div>
          <h2 id="passkeys-title">{t("me.passkeys")}</h2>
          <span class="caption">{t("me.passkeys_hint")}</span>
        </div>
        <Button
          disabled={!items || items.length >= MAX_PASSKEYS}
          onClick={() => setAdding(true)}
        >
          {t("me.passkey_add")}
        </Button>
      </div>
      <ResourceState resource={passkeys} reload={refresh} />
      {items && (
        <TableScroll label={t("me.passkeys")}>
          <thead>
            <tr>
              <th scope="col">{t("me.passkey_label")}</th>
              <th scope="col">{t("me.passkey_created")}</th>
              <th scope="col">{t("me.passkey_used")}</th>
              <th scope="col">{t("me.actions")}</th>
            </tr>
          </thead>
          <tbody>
            {items.map((passkey) => (
              <tr key={passkey.id}>
                <th scope="row">{passkey.label}</th>
                <td class="mono">{dateTime(passkey.created_at, locale)}</td>
                <td class="mono">
                  {passkey.last_used_at === null
                    ? t("me.passkey_never")
                    : dateTime(passkey.last_used_at, locale)}
                </td>
                <td>
                  {items.length === 1 ? (
                    <span class="caption">{t("me.passkey_last")}</span>
                  ) : (
                    <Button
                      variant="danger-outline"
                      aria-label={`${passkey.label} ${t("me.passkey_remove")}`}
                      onClick={() => setRemoving(passkey)}
                    >
                      {t("me.passkey_remove")}
                    </Button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </TableScroll>
      )}
      {adding && (
        <AddPasskeyDialog
          onClose={() => setAdding(false)}
          onDone={() => {
            setAdding(false);
            refresh();
          }}
        />
      )}
      {removing && (
        <ConfirmDialog
          tone="danger"
          title={t("me.passkey_remove_title", { label: removing.label })}
          caption={t("me.passkey_remove_caption")}
          warning={t("me.passkey_remove_warning")}
          confirm={t("me.passkey_remove")}
          onClose={() => setRemoving(undefined)}
          onFailed={refresh}
          onConfirm={async () => {
            await services.api.removePasskey(removing.id);
            setRemoving(undefined);
            refresh();
          }}
        />
      )}
    </section>
  );
}

function Sessions() {
  const { services, t, locale } = useAdmin();
  const [sessions, reload] = useResource(services.api.sessions);
  const [ended, setEnded] = useState(false);
  const { busy, problem, run } = useTask();

  async function end(session: OwnSessionView) {
    setEnded(false);
    const error = await run(() => services.api.revokeSession(session.id));
    setEnded(!error);
    await reload();
  }
  return (
    <section class="card" aria-labelledby="sessions-title">
      <div class="card__head">
        <div>
          <h2 id="sessions-title">{t("me.sessions")}</h2>
          <span class="caption">{t("me.sessions_hint")}</span>
        </div>
      </div>
      {problem && <Notice tone="danger">{problem}</Notice>}
      {ended && <Notice tone="success">{t("me.session_ended")}</Notice>}
      <ResourceState resource={sessions} reload={() => void reload()} />
      {sessions.value && (
        <TableScroll label={t("me.sessions")}>
          <thead>
            <tr>
              <th scope="col">{t("me.session")}</th>
              <th scope="col">{t("me.session_started")}</th>
              <th scope="col">{t("me.session_seen")}</th>
              <th scope="col">{t("me.session_expires")}</th>
              <th scope="col">{t("me.actions")}</th>
            </tr>
          </thead>
          <tbody>
            {sessions.value.map((session) => (
              <tr key={session.id}>
                <th scope="row">
                  {t(
                    session.current ? "me.session_current" : "me.session_other",
                  )}
                  <span class="mono caption"> {session.id.slice(0, 8)}</span>
                </th>
                <td class="mono">{dateTime(session.created_at, locale)}</td>
                <td class="mono">{dateTime(session.last_seen_at, locale)}</td>
                <td class="mono">
                  {dateTime(session.absolute_expires_at, locale)}
                </td>
                <td>
                  {session.current ? (
                    <span class="caption">—</span>
                  ) : (
                    <Button
                      disabled={busy}
                      aria-label={`${t("me.session_other")} ${session.id.slice(0, 8)} ${t("me.session_end")}`}
                      onClick={() => void end(session)}
                    >
                      {t("me.session_end")}
                    </Button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </TableScroll>
      )}
    </section>
  );
}

export function Me() {
  const { t, locale } = useAdmin();
  const session = useSession();
  return (
    <PageLayout title={t("me.title")} caption={t("me.caption")}>
      <section class="card card--padded">
        <h2>{session.display_name}</h2>
        <Facts
          items={[
            [
              t("role.label"),
              <>
                <RoleBadge role={session.role} />{" "}
                <span>{t(`role.${session.role}`)}</span>
              </>,
            ],
            [t("me.id"), <span class="mono">{session.operator_id}</span>],
            [
              t("me.absolute"),
              <span class="mono">
                {dateTime(session.absolute_expires_at, locale)}
              </span>,
            ],
          ]}
        />
      </section>
      <Passkeys />
      <Sessions />
    </PageLayout>
  );
}
