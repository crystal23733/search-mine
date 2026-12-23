import type { CommandResult, SwitchView } from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { SERVICE_REASONS } from "../services/notices";
import { dateTime } from "../services/time";
import { Button } from "../ui/atoms/Button";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { CommandDialog } from "../ui/organisms/CommandDialog";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

/** Sends the revision the page read; another change in between makes it a conflict. */
function SwitchDialog({
  entry,
  onClose,
  onDone,
}: {
  entry: SwitchView;
  onClose(): void;
  onDone(result: CommandResult): void;
}) {
  const { t, label } = useAdmin();
  const name = label("switch_key", entry.key);
  const enabled = !entry.enabled;
  return (
    <CommandDialog
      tone={enabled ? "default" : "danger"}
      title={t(enabled ? "switch.on_title" : "switch.off_title", { name })}
      caption={t(enabled ? "switch.on_caption" : "switch.off_caption")}
      facts={[
        [t("switch.state"), t(entry.enabled ? "switch.on" : "switch.off")],
        [t("switch.effect"), label("switch_effect", entry.key)],
        [t("switch.revision"), String(entry.revision)],
      ]}
      confirm={t(enabled ? "switch.turn_on" : "switch.turn_off")}
      reasons={SERVICE_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="service_reason"
      reauth
      command={(reason) => ({
        kind: "switch_set",
        key: entry.key,
        enabled,
        revision: entry.revision,
        reason,
      })}
      onClose={onClose}
      onDone={onDone}
    />
  );
}

export function Switches() {
  const { services, t, label, locale } = useAdmin();
  const { permissions } = useSession();
  const manage = permissions.includes("manage_service");
  const [view, reload] = useResource((background) =>
    services.api.service(background),
  );
  const [open, setOpen] = useState<SwitchView>();
  const [done, setDone] = useState<CommandResult>();
  return (
    <PageLayout title={t("switch.title")} caption={t("switch.caption")}>
      {done && (
        <Notice tone={done === "applied" ? "success" : "warning"}>
          {t(done === "conflict" ? "switch.conflict" : `command.done_${done}`)}
        </Notice>
      )}
      {open && (
        <SwitchDialog
          entry={open}
          onClose={() => setOpen(undefined)}
          onDone={(result) => {
            setOpen(undefined);
            setDone(result);
            void reload();
          }}
        />
      )}
      <section class="card">
        <Loaded resource={view} reload={() => void reload()}>
          {(value) => (
            <TableScroll label={t("switch.list")}>
              <thead>
                <tr>
                  <th scope="col">{t("switch.name")}</th>
                  <th scope="col">{t("switch.effect")}</th>
                  <th scope="col">{t("switch.state")}</th>
                  <th scope="col">{t("switch.last")}</th>
                  {manage && (
                    <th scope="col">
                      <span class="visually-hidden">{t("notice.actions")}</span>
                    </th>
                  )}
                </tr>
              </thead>
              <tbody>
                {value.switches.map((entry) => {
                  const name = label("switch_key", entry.key);
                  return (
                    <tr key={entry.key}>
                      <th scope="row">
                        <span class="cell-line">{name}</span>
                        <span class="caption mono cell-line">{entry.key}</span>
                      </th>
                      <td>{label("switch_effect", entry.key)}</td>
                      <td>
                        <span
                          class={`service-state service-state--${entry.enabled ? "on" : "off"}`}
                        >
                          {t(entry.enabled ? "switch.on" : "switch.off")}
                        </span>
                      </td>
                      <td>
                        {entry.updated_at === null ? (
                          <span class="caption">{t("switch.never")}</span>
                        ) : (
                          <>
                            <span class="cell-line">
                              {entry.updated_by ?? t("notice.removed_operator")}
                            </span>
                            {entry.reason && (
                              <span class="caption cell-line">
                                {label("service_reason", entry.reason)}
                              </span>
                            )}
                            <span class="caption mono cell-line">
                              {dateTime(entry.updated_at, locale)}
                            </span>
                          </>
                        )}
                      </td>
                      {manage && (
                        <td>
                          <Button
                            variant={
                              entry.enabled ? "danger-outline" : "secondary"
                            }
                            aria-label={t(
                              entry.enabled
                                ? "switch.turn_off_label"
                                : "switch.turn_on_label",
                              { name },
                            )}
                            onClick={() => {
                              setDone(undefined);
                              setOpen(entry);
                            }}
                          >
                            {t(
                              entry.enabled
                                ? "switch.turn_off"
                                : "switch.turn_on",
                            )}
                          </Button>
                        </td>
                      )}
                    </tr>
                  );
                })}
              </tbody>
            </TableScroll>
          )}
        </Loaded>
      </section>
    </PageLayout>
  );
}
