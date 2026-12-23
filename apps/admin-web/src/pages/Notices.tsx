import type {
  CommandResult,
  NoticeKind,
  NoticeView,
} from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { count } from "../services/format";
import {
  emptyDraft,
  fromLocalInput,
  NOTICE_SPAN,
  noticeTexts,
  SERVICE_REASONS,
} from "../services/notices";
import { dateTime } from "../services/time";
import { Button } from "../ui/atoms/Button";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin, useSession } from "../ui/context";
import { Loaded } from "../ui/molecules/Loaded";
import { TableScroll } from "../ui/molecules/TableScroll";
import { CommandDialog } from "../ui/organisms/CommandDialog";
import {
  NoticeEditor,
  type Start,
  startSeconds,
  TimeFields,
} from "../ui/organisms/NoticeEditor";
import { PageLayout } from "../ui/templates/PageLayout";
import { useResource } from "../ui/useResource";

const KINDS: readonly NoticeKind[] = ["info", "incident"];

/** The English title, which every notice has. */
export function headline(notice: NoticeView): string {
  return (
    (notice.texts.find((text) => text.locale === "en") ?? notice.texts[0])
      ?.title ?? ""
  );
}

interface Outcome {
  onClose(): void;
  onDone(result: CommandResult): void;
}

/**
 * The id is made once per dialog: an edit after an unanswered attempt changes the command key
 * but not the notice, so the game server cannot show the same notice twice.
 */
function PublishDialog(outcome: Outcome) {
  const { services, t, label } = useAdmin();
  const [noticeId] = useState(() => crypto.randomUUID());
  const [kind, setKind] = useState<NoticeKind>("info");
  const [start, setStart] = useState<Start>({ now: true });
  const [end, setEnd] = useState("");
  const [draft, setDraft] = useState(emptyDraft);
  const texts = noticeTexts(draft);
  const now = services.session.now();
  const starts = startSeconds(start, now);
  const ends = fromLocalInput(end);
  const timed =
    starts !== undefined &&
    ends !== undefined &&
    ends > Math.max(starts, now) &&
    ends - starts <= NOTICE_SPAN;
  const kindsId = "notice-kinds";
  return (
    <CommandDialog
      {...outcome}
      title={t("notice.publish_title")}
      caption={t("notice.publish_caption")}
      confirm={t("notice.publish_confirm")}
      reasons={SERVICE_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="service_reason"
      reauth={false}
      complete={texts !== undefined && timed}
      command={(reason) => ({
        kind: "notice_publish",
        notice_id: noticeId,
        notice_kind: kind,
        starts_at: start.now ? null : starts!,
        ends_at: ends!,
        texts: texts!,
        reason,
      })}
    >
      <fieldset class="choice-group" aria-labelledby={kindsId}>
        <legend id={kindsId}>{t("notice.kind")}</legend>
        <div class="choice-chips">
          {KINDS.map((value) => (
            <label key={value} class="choice-chip">
              <input
                type="radio"
                name="notice-kind"
                checked={kind === value}
                onChange={() => setKind(value)}
              />
              <span>{label("notice_kind", value)}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <TimeFields
        start={start}
        end={end}
        onStart={setStart}
        onEnd={setEnd}
        problem={
          starts !== undefined && ends !== undefined && !timed
            ? t("time.notice_span")
            : undefined
        }
      />
      <NoticeEditor draft={draft} onChange={setDraft} />
    </CommandDialog>
  );
}

function WithdrawDialog({
  notice,
  ...outcome
}: { notice: NoticeView } & Outcome) {
  const { t, label, locale } = useAdmin();
  const title = headline(notice);
  return (
    <CommandDialog
      {...outcome}
      title={t("notice.withdraw_title", { title })}
      caption={t("notice.withdraw_caption")}
      facts={[
        [t("notice.kind"), label("notice_kind", notice.kind)],
        [
          t("notice.period"),
          `${dateTime(notice.starts_at, locale)} ~ ${dateTime(notice.ends_at, locale)}`,
        ],
      ]}
      confirm={t("notice.withdraw_confirm")}
      reasons={SERVICE_REASONS}
      reasonLabel={t("command.reason")}
      reasonPrefix="service_reason"
      reauth={false}
      command={(reason) => ({
        kind: "notice_withdraw",
        notice_id: notice.id,
        reason,
      })}
    />
  );
}

/** A maintenance notice closes with its window, on the maintenance page. */
const withdrawable = (notice: NoticeView) =>
  notice.kind !== "maintenance" &&
  (notice.state === "scheduled" || notice.state === "showing");

export function Notices() {
  const { services, t, label, locale } = useAdmin();
  const { permissions } = useSession();
  const manage = permissions.includes("manage_notices");
  const [view, reload] = useResource((background) =>
    services.api.service(background),
  );
  const [open, setOpen] = useState<"new" | NoticeView>();
  const [done, setDone] = useState<CommandResult>();
  const outcome: Outcome = {
    onClose: () => setOpen(undefined),
    onDone: (result) => {
      setOpen(undefined);
      setDone(result);
      void reload();
    },
  };
  return (
    <PageLayout
      title={t("notice.title")}
      caption={t("notice.caption")}
      action={
        manage && (
          <Button
            variant="primary"
            onClick={() => {
              setDone(undefined);
              setOpen("new");
            }}
          >
            {t("notice.new")}
          </Button>
        )
      }
    >
      {done && (
        <Notice tone={done === "applied" ? "success" : "warning"}>
          {t(`command.done_${done}`)}
        </Notice>
      )}
      {open === "new" && <PublishDialog {...outcome} />}
      {open && open !== "new" && <WithdrawDialog notice={open} {...outcome} />}
      <section class="card">
        <Loaded resource={view} reload={() => void reload()}>
          {(value) =>
            value.notices.length === 0 ? (
              <p class="resource-state caption">{t("notice.empty")}</p>
            ) : (
              <TableScroll label={t("notice.list")}>
                <thead>
                  <tr>
                    <th scope="col">{t("notice.state")}</th>
                    <th scope="col">{t("notice.kind")}</th>
                    <th scope="col">{t("notice.period")}</th>
                    <th scope="col">{t("notice.headline")}</th>
                    <th scope="col">{t("notice.languages")}</th>
                    <th scope="col">{t("notice.created_by")}</th>
                    {manage && (
                      <th scope="col">
                        <span class="visually-hidden">
                          {t("notice.actions")}
                        </span>
                      </th>
                    )}
                  </tr>
                </thead>
                <tbody>
                  {value.notices.map((notice) => (
                    <tr key={notice.id}>
                      <th scope="row">
                        <span
                          class={`service-state service-state--${notice.state}`}
                        >
                          {label("notice_state", notice.state)}
                        </span>
                      </th>
                      <td>{label("notice_kind", notice.kind)}</td>
                      <td>
                        <span class="mono cell-line">
                          {dateTime(notice.starts_at, locale)}
                        </span>
                        <span class="mono cell-line">
                          ~{" "}
                          {dateTime(
                            notice.withdrawn_at ?? notice.ends_at,
                            locale,
                          )}
                        </span>
                      </td>
                      <td lang="en">{headline(notice)}</td>
                      <td
                        title={notice.texts
                          .map((text) => text.locale)
                          .join(", ")}
                      >
                        {t("notice.language_count", {
                          count: count(notice.texts.length, locale),
                        })}
                      </td>
                      <td>
                        <span class="cell-line">
                          {notice.created_by ?? t("notice.removed_operator")}
                        </span>
                        {notice.withdrawn_by && (
                          <span class="caption cell-line">
                            {t("notice.withdrawn_by", {
                              name: notice.withdrawn_by,
                            })}
                          </span>
                        )}
                      </td>
                      {manage && (
                        <td>
                          {withdrawable(notice) && (
                            <Button
                              variant="text"
                              aria-label={t("notice.withdraw_label", {
                                title: headline(notice),
                              })}
                              onClick={() => {
                                setDone(undefined);
                                setOpen(notice);
                              }}
                            >
                              {t("notice.withdraw")}
                            </Button>
                          )}
                        </td>
                      )}
                    </tr>
                  ))}
                </tbody>
              </TableScroll>
            )
          }
        </Loaded>
      </section>
    </PageLayout>
  );
}
