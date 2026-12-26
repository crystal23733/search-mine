import type { InvitationView, OperatorView, Role } from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { dateTime } from "../services/time";
import { RoleBadge } from "../ui/atoms/Badge";
import { Button } from "../ui/atoms/Button";
import { Dialog } from "../ui/atoms/Dialog";
import { Field } from "../ui/atoms/Field";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Facts } from "../ui/molecules/Facts";
import { ResourceState } from "../ui/molecules/ResourceState";
import { TableScroll } from "../ui/molecules/TableScroll";
import { ConfirmDialog } from "../ui/organisms/ConfirmDialog";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

const ROLES: readonly Role[] = ["viewer", "moderator", "owner"];

function RoleField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: Role;
  onChange(role: Role): void;
}) {
  const { t } = useAdmin();
  return (
    <Field label={label}>
      {(control) => (
        <select
          {...control}
          value={value}
          onChange={(event) => onChange(event.currentTarget.value as Role)}
        >
          {ROLES.map((role) => (
            <option key={role} value={role}>
              {role} · {t(`role.${role}`)}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
}

function InviteDialog({
  onClose,
  onCreated,
}: {
  onClose(): void;
  onCreated(invitation: InvitationView): void;
}) {
  const { services, t } = useAdmin();
  const [role, setRole] = useState<Role>("viewer");
  return (
    <ConfirmDialog
      title={t("operators.invite_title")}
      caption={t("operators.invite_caption")}
      warning={
        role === "owner" ? t("operators.invite_owner_warning") : undefined
      }
      confirm={t("operators.invite_submit")}
      onClose={onClose}
      onConfirm={async () => onCreated(await services.api.invite(role))}
    >
      <RoleField label={t("role.label")} value={role} onChange={setRole} />
    </ConfirmDialog>
  );
}

/** A code that brings this disabled operator back to the same record, with a new passkey. */
function RejoinDialog({
  operator,
  onClose,
  onFailed,
  onCreated,
}: {
  operator: OperatorView;
  onClose(): void;
  onFailed(): void;
  onCreated(invitation: InvitationView): void;
}) {
  const { services, t } = useAdmin();
  const [role, setRole] = useState<Role>(operator.role);
  return (
    <ConfirmDialog
      title={t("operators.rejoin_title", { name: operator.display_name })}
      caption={t("operators.invite_caption")}
      facts={[[t("me.id"), <span class="mono">{operator.id}</span>]]}
      warning={t("operators.rejoin_warning")}
      confirm={t("operators.rejoin_submit")}
      onClose={onClose}
      onFailed={onFailed}
      onConfirm={async () =>
        onCreated(await services.api.invite(role, operator.id))
      }
    >
      <RoleField
        label={t("operators.rejoin_role")}
        value={role}
        onChange={setRole}
      />
    </ConfirmDialog>
  );
}

function CodeDialog({
  invitation,
  onClose,
}: {
  invitation: InvitationView;
  onClose(): void;
}) {
  const { services, t, locale } = useAdmin();
  const [copied, setCopied] = useState<boolean>();
  return (
    <Dialog
      title={t("operators.code_title")}
      caption={t("operators.code_caption")}
      onClose={onClose}
    >
      <div class="dialog__body">
        <output class="invitation-code">{invitation.code}</output>
        <Facts
          items={[
            [t("role.label"), <RoleBadge role={invitation.role} />],
            [
              t("operators.code_expires"),
              <span class="mono">
                {dateTime(invitation.expires_at, locale)}
              </span>,
            ],
          ]}
        />
        <p class="caption">{t("operators.code_hint")}</p>
        {copied !== undefined && (
          <Notice tone={copied ? "success" : "danger"}>
            {t(copied ? "app.copied" : "app.copy_failed")}
          </Notice>
        )}
      </div>
      <div class="dialog__actions">
        <Button
          onClick={() =>
            void services.copy(invitation.code).then(
              () => setCopied(true),
              () => setCopied(false),
            )
          }
        >
          {t("app.copy")}
        </Button>
        <Button variant="primary" onClick={onClose}>
          {t("app.close")}
        </Button>
      </div>
    </Dialog>
  );
}

interface ChangeProps {
  operator: OperatorView;
  onClose(): void;
  onFailed(): void;
  onDone(message: string): void;
}

function RoleDialog({ operator, onClose, onFailed, onDone }: ChangeProps) {
  const { services, t } = useAdmin();
  const [role, setRole] = useState<Role>(operator.role);
  const name = operator.display_name;
  return (
    <ConfirmDialog
      title={t("operators.role_title", { name })}
      caption={t("operators.role_caption")}
      facts={[
        [t("me.id"), <span class="mono">{operator.id}</span>],
        [t("operators.role_current"), <RoleBadge role={operator.role} />],
      ]}
      warning={
        role === "owner" ? t("operators.invite_owner_warning") : undefined
      }
      confirm={t("operators.role_submit")}
      ready={role !== operator.role}
      onClose={onClose}
      onFailed={onFailed}
      onConfirm={async () => {
        await services.api.changeRole(operator.id, {
          role,
          revision: operator.revision,
        });
        onDone(t("operators.done_role", { name, role }));
      }}
    >
      <RoleField
        label={t("operators.role_new")}
        value={role}
        onChange={setRole}
      />
    </ConfirmDialog>
  );
}

function DisableDialog({ operator, onClose, onFailed, onDone }: ChangeProps) {
  const { services, t } = useAdmin();
  const name = operator.display_name;
  return (
    <ConfirmDialog
      tone="danger"
      title={t("operators.disable_title", { name })}
      caption={t("operators.disable_caption")}
      facts={[
        [t("me.id"), <span class="mono">{operator.id}</span>],
        [t("role.label"), <RoleBadge role={operator.role} />],
      ]}
      warning={t("operators.disable_warning")}
      confirm={t("operators.disable")}
      onClose={onClose}
      onFailed={onFailed}
      onConfirm={async () => {
        await services.api.disable(operator.id, operator.revision);
        onDone(t("operators.done_disable", { name }));
      }}
    />
  );
}

type Open =
  | { kind: "invite" }
  | { kind: "code"; invitation: InvitationView }
  | { kind: "role" | "disable" | "rejoin"; id: string };

export function Operators() {
  const { services, t, locale } = useAdmin();
  const session = useSession();
  const manages = session.permissions.includes("manage_operators");
  const [operators, reload] = useResource(services.api.operators);
  const [open, setOpen] = useState<Open>();
  const [done, setDone] = useState("");
  const close = () => setOpen(undefined);
  const refresh = () => void reload();
  // Read from the list each time, so a refused change is retried with the current revision.
  const target =
    open && "id" in open
      ? operators.value?.find((operator) => operator.id === open.id)
      : undefined;
  const change: Omit<ChangeProps, "operator"> = {
    onClose: close,
    onFailed: refresh,
    onDone: (message) => {
      close();
      setDone(message);
      refresh();
    },
  };

  return (
    <PageLayout
      title={t("operators.title")}
      caption={t("operators.caption")}
      action={
        manages && (
          <Button variant="primary" onClick={() => setOpen({ kind: "invite" })}>
            {t("operators.invite")}
          </Button>
        )
      }
    >
      {done && <Notice tone="success">{done}</Notice>}
      <section class="card" aria-label={t("operators.title")}>
        <ResourceState resource={operators} reload={refresh} />
        {operators.value && (
          <TableScroll label={t("operators.title")}>
            <thead>
              <tr>
                <th scope="col">{t("operators.name")}</th>
                <th scope="col">{t("role.label")}</th>
                <th scope="col">{t("operators.status")}</th>
                <th scope="col">{t("operators.created")}</th>
                <th scope="col">{t("me.actions")}</th>
              </tr>
            </thead>
            <tbody>
              {operators.value.map((operator) => {
                const own = operator.id === session.operator_id;
                return (
                  <tr key={operator.id}>
                    <th scope="row">
                      {operator.display_name}
                      {own && (
                        <span class="badge badge--plain">
                          {t("operators.you")}
                        </span>
                      )}
                      <span class="mono caption table__id">{operator.id}</span>
                    </th>
                    <td>
                      <RoleBadge role={operator.role} />
                    </td>
                    <td>
                      {operator.disabled_at === null ? (
                        <span class="outcome outcome--succeeded">
                          {t("operators.active")}
                        </span>
                      ) : (
                        <span class="caption">
                          {t("operators.disabled", {
                            date: dateTime(operator.disabled_at, locale),
                          })}
                        </span>
                      )}
                    </td>
                    <td class="mono">
                      {dateTime(operator.created_at, locale)}
                    </td>
                    <td>
                      {own ? (
                        <span class="caption">{t("operators.own")}</span>
                      ) : operator.status === "disabled" ? (
                        manages ? (
                          <Button
                            aria-label={`${operator.display_name} ${t("operators.rejoin_invite")}`}
                            onClick={() =>
                              setOpen({ kind: "rejoin", id: operator.id })
                            }
                          >
                            {t("operators.rejoin_invite")}
                          </Button>
                        ) : (
                          <span class="caption">{t("operators.rejoin")}</span>
                        )
                      ) : (
                        operator.status === "active" && (
                          <div class="table__actions">
                            <Button
                              aria-label={`${operator.display_name} ${t("operators.change_role")}`}
                              onClick={() =>
                                setOpen({ kind: "role", id: operator.id })
                              }
                            >
                              {t("operators.change_role")}
                            </Button>
                            <Button
                              variant="danger-outline"
                              aria-label={`${operator.display_name} ${t("operators.disable")}`}
                              onClick={() =>
                                setOpen({ kind: "disable", id: operator.id })
                              }
                            >
                              {t("operators.disable")}
                            </Button>
                          </div>
                        )
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </TableScroll>
        )}
      </section>
      {open?.kind === "invite" && (
        <InviteDialog
          onClose={close}
          onCreated={(invitation) => setOpen({ kind: "code", invitation })}
        />
      )}
      {open?.kind === "rejoin" && target && (
        <RejoinDialog
          operator={target}
          onClose={close}
          onFailed={refresh}
          onCreated={(invitation) => setOpen({ kind: "code", invitation })}
        />
      )}
      {open?.kind === "code" && (
        <CodeDialog invitation={open.invitation} onClose={close} />
      )}
      {open?.kind === "role" && target && (
        <RoleDialog operator={target} {...change} />
      )}
      {open?.kind === "disable" && target && (
        <DisableDialog operator={target} {...change} />
      )}
    </PageLayout>
  );
}
