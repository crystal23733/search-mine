import type { AccountSummary } from "@liar/admin-protocol";
import { useState } from "preact/hooks";
import { matchPath, playerPath } from "../routes";
import { AppLink } from "../ui/atoms/AppLink";
import { Button } from "../ui/atoms/Button";
import { Field } from "../ui/atoms/Field";
import { MatchId } from "../ui/atoms/MatchId";
import { Notice } from "../ui/atoms/Notice";
import { useAdmin } from "../ui/context";
import { TableScroll } from "../ui/molecules/TableScroll";
import { PageLayout } from "../ui/templates/PageLayout";
import { failureCode } from "../ui/useResource";
import { useTask } from "../ui/useTask";

interface Found {
  query: string;
  accounts: AccountSummary[];
  match: string | null;
  next: string | null;
}

/** The search stays on this screen only: it is not put in the address or browser storage. */
export function Players() {
  const { services, t } = useAdmin();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Found>();
  const task = useTask();

  async function search(after?: string) {
    const asked = after === undefined ? query.trim() : found?.query;
    // Enter still submits while a search runs; that answer must not land under a new query.
    if (!asked || task.busy) return;
    // A new search never leaves the previous answer on screen as if it were this one's.
    if (after === undefined) setFound(undefined);
    const failure = await task.run(async () => {
      const result = await services.api.search(asked, after);
      setFound((previous) => ({
        query: asked,
        accounts: [
          ...(after === undefined ? [] : (previous?.accounts ?? [])),
          ...result.accounts,
        ],
        match:
          after === undefined ? result.match_id : (previous?.match ?? null),
        next: result.next,
      }));
    });
    if (failure && failureCode(failure) === "invalid")
      task.setProblem(t("players.invalid"));
  }

  return (
    <PageLayout title={t("players.title")} caption={t("players.caption")}>
      <search aria-label={t("players.title")}>
        <form
          class="filters"
          onSubmit={(event) => {
            event.preventDefault();
            void search();
          }}
        >
          <Field label={t("players.query")} hint={t("players.hint")}>
            {(control) => (
              <input
                {...control}
                type="search"
                value={query}
                maxLength={64}
                autoComplete="off"
                spellcheck={false}
                onInput={(event) => setQuery(event.currentTarget.value)}
              />
            )}
          </Field>
          <Button type="submit" variant="primary" disabled={task.busy}>
            {t("players.search")}
          </Button>
        </form>
      </search>
      {task.problem && <Notice tone="danger">{task.problem}</Notice>}
      {found && (
        <section
          class="card"
          aria-label={t("players.results_for", { query: found.query })}
        >
          {found.match && (
            <p class="card__note">
              <AppLink href={matchPath(found.match)}>
                {t("players.open_match")} <MatchId id={found.match} />
              </AppLink>
            </p>
          )}
          {found.accounts.length === 0 ? (
            <p class="resource-state caption">{t("players.none")}</p>
          ) : (
            <TableScroll label={t("players.results")} busy={task.busy}>
              <thead>
                <tr>
                  <th scope="col">{t("player.nickname")}</th>
                  <th scope="col">{t("player.id")}</th>
                  <th scope="col">{t("player.joined")}</th>
                  <th scope="col">{t("player.last_seen")}</th>
                </tr>
              </thead>
              <tbody>
                {found.accounts.map((account) => (
                  <tr key={account.id}>
                    <th scope="row">
                      <AppLink href={playerPath(account.id)}>
                        {account.nickname ?? t("seat.unnamed")}
                      </AppLink>
                    </th>
                    <td class="mono">{account.id}</td>
                    <td class="mono">{account.created_on}</td>
                    <td class="mono">{account.last_seen_on}</td>
                  </tr>
                ))}
              </tbody>
            </TableScroll>
          )}
          {found.next && (
            <div class="card__foot">
              <Button
                disabled={task.busy}
                onClick={() => void search(found.next ?? undefined)}
              >
                {t("players.more")}
              </Button>
            </div>
          )}
        </section>
      )}
    </PageLayout>
  );
}
