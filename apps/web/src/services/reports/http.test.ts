// @vitest-environment node
import { expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../../test/auth-ports";
import { AccountRestricted } from "../restriction";
import { AuthError } from "../auth/types";
import { createReportsHttp } from "./http";

const MATCH = "c0000000-0000-4000-8000-000000000001";
const context = { kind: "match", match_id: MATCH, seat: 1 } as const;

function reply(body: unknown, status: number) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

async function setup() {
  const { auth } = authTestPorts(TEST_ACCOUNT, true);
  await auth.refresh();
  const account = auth.read().account!;
  const fetcher = vi.fn<typeof fetch>();
  const owner = { accountId: account.id, revision: auth.revision() };
  return {
    auth,
    fetcher,
    owner,
    api: createReportsHttp(auth, fetcher),
    signal: new AbortController().signal,
  };
}

test("a report names a context, a seat and a reason with the session's proof, and nothing else", async () => {
  const { api, fetcher, owner, signal } = await setup();
  fetcher.mockResolvedValueOnce(reply({ v: 1 }, 202));
  await api.send(owner, context, "abusive_play", signal);
  const [url, init] = fetcher.mock.calls[0]!;
  expect(url).toBe("/api/v2/reports");
  expect(init).toMatchObject({
    method: "POST",
    cache: "no-store",
    redirect: "error",
    credentials: "same-origin",
    headers: {
      "content-type": "application/json",
      "x-liar-csrf": "fixture-memory-csrf",
    },
  });
  expect(JSON.parse(init!.body as string)).toEqual({
    v: 1,
    context,
    reason: "abusive_play",
  });
});

test("the server's refusals keep their codes, and anything unreadable cannot be sent", async () => {
  const { api, fetcher, owner, signal } = await setup();
  for (const [code, status] of [
    ["not_found", 404],
    ["report_limit", 429],
    ["rate_limited", 429],
    ["feature_disabled", 503],
    ["unavailable", 503],
    ["malformed", 400],
  ] as const) {
    fetcher.mockResolvedValueOnce(reply({ error: code }, status));
    await expect(
      api.send(owner, context, "abusive_play", signal),
    ).rejects.toMatchObject({ code });
  }
  // An acceptance must say only its version; a stranger answer is not taken as sent.
  fetcher.mockResolvedValueOnce(reply({ v: 1, id: MATCH }, 202));
  await expect(
    api.send(owner, context, "abusive_play", signal),
  ).rejects.toMatchObject({ code: "unavailable" });
  fetcher.mockResolvedValueOnce(reply({ v: 1 }, 200));
  await expect(
    api.send(owner, context, "abusive_play", signal),
  ).rejects.toMatchObject({ code: "unavailable" });
  fetcher.mockResolvedValueOnce(reply({ error: "something_new" }, 400));
  await expect(
    api.send(owner, context, "abusive_play", signal),
  ).rejects.toMatchObject({ code: "unavailable" });
  fetcher.mockRejectedValueOnce(new TypeError("offline"));
  await expect(
    api.send(owner, context, "abusive_play", signal),
  ).rejects.toMatchObject({ code: "unavailable" });
});

test("a suspended reporter is told about the suspension, and a lost session asks to sign in", async () => {
  const { api, fetcher, owner, signal } = await setup();
  const restriction = {
    kind: "play_suspension",
    ends_at: 1_800_000_000,
    reason: "abusive_play",
  };
  fetcher.mockResolvedValueOnce(
    reply({ error: "account_restricted", restriction }, 403),
  );
  const refused = await api
    .send(owner, context, "abusive_play", signal)
    .catch((error: unknown) => error);
  expect(refused).toBeInstanceOf(AccountRestricted);
  expect((refused as AccountRestricted).restriction).toEqual(restriction);
  fetcher.mockResolvedValueOnce(reply({ error: "unauthorized" }, 401));
  await expect(
    api.send(owner, context, "abusive_play", signal),
  ).rejects.toBeInstanceOf(AuthError);
});
