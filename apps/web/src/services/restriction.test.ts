// @vitest-environment node
import { expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../test/auth-ports";
import { createAuthenticatedRequests } from "./auth/requests";
import { createDailyHttp } from "./daily/http";
import { createLobbyHttp } from "./online/http";
import { AccountRestricted, decodeRestriction, endText } from "./restriction";
import { createRoomsHttp } from "./rooms/http";

const restriction = {
  kind: "play_suspension",
  ends_at: 1_800_086_400,
  reason: "abusive_play",
} as const;
const account = "a0000000-0000-4000-8000-000000000001";
const owner = { accountId: account, revision: 1 };
const json = (raw: unknown, status: number) =>
  new Response(JSON.stringify(raw), {
    status,
    headers: { "content-type": "application/json" },
  });

test("a restriction is read strictly: only known kinds and reasons, no extra fields", () => {
  expect(decodeRestriction(restriction)).toEqual(restriction);
  expect(decodeRestriction({ ...restriction, ends_at: null }).ends_at).toBe(
    null,
  );
  for (const wrong of [
    { ...restriction, kind: "ranking_exclusion" },
    { ...restriction, reason: "spam" },
    { ...restriction, ends_at: -1 },
    { ...restriction, operator: "op_moderator1" },
    { ...restriction, memo: "note" },
  ])
    expect(() => decodeRestriction(wrong)).toThrow();
});

test("the end is shown in the player's language and time zone, or as no end", () => {
  const at = 1_800_000_000;
  expect(endText("ko", at, "Asia/Seoul")).toMatch(
    /^2027년 1월 15일 오후 5:00 GMT\+9$/,
  );
  expect(endText("en", at, "UTC")).toMatch(/^January 15, 2027.*8:00 AM UTC$/);
  expect(endText("ja", at, "Asia/Tokyo")).toMatch(/^2027年1月15日 17:00 JST$/);
  expect(endText("de", null, "UTC")).toBeNull();
});

test("the lobby's refusal becomes one restriction failure, and anything else stays an outage", async () => {
  const auth = {
    execute: async (
      _owner: unknown,
      work: (context: {
        sessionRevision: string;
        csrf: string;
        signal: AbortSignal;
      }) => Promise<unknown>,
      signal?: AbortSignal,
    ) =>
      work({
        sessionRevision: "b0000000-0000-4000-8000-000000000001",
        csrf: "proof",
        signal: signal!,
      }),
  };
  const run = (raw: unknown, status = 403) =>
    createLobbyHttp(
      auth as never,
      vi.fn(async () => json(raw, status)),
    )(
      owner,
      { type: "queue_join", difficulty: "normal" },
      new AbortController().signal,
    );
  const refused = await run({ error: "account_restricted", restriction }).catch(
    (error: unknown) => error,
  );
  expect(refused).toBeInstanceOf(AccountRestricted);
  expect(refused).toMatchObject({ code: "account_restricted", restriction });
  for (const raw of [
    { error: "account_restricted" },
    { error: "busy", restriction },
    { error: "account_restricted", restriction: { ...restriction, x: 1 } },
  ])
    await expect(run(raw)).rejects.toMatchObject({ code: "unavailable" });
});

test("a room refusal carries the same restriction", async () => {
  const { auth } = authTestPorts(TEST_ACCOUNT, true);
  await auth.refresh();
  const signed = {
    accountId: auth.read().account!.id,
    revision: auth.revision(),
  };
  const reply = (payload: unknown, status: number) =>
    new Response(JSON.stringify({ v: 2, server_time_ms: 1, payload }), {
      status,
      headers: { "content-type": "application/json" },
    });
  const fetcher = vi.fn<typeof fetch>();
  fetcher.mockResolvedValueOnce(
    reply({ type: "restricted", restriction }, 403),
  );
  fetcher.mockResolvedValueOnce(
    reply({ type: "restricted", restriction }, 200),
  );
  const api = createRoomsHttp(auth, fetcher);
  const create = () =>
    api.command(
      signed,
      {
        type: "create",
        request_id: "b0000000-0000-4000-8000-000000000001",
        options: { capacity: 4, visibility: "private", title: null },
      } as never,
      new AbortController().signal,
    );
  await expect(create()).rejects.toMatchObject({
    code: "account_restricted",
    restriction,
  });
  await expect(create()).rejects.toMatchObject({ code: "malformed" });
});

test("an official daily refusal carries it too, only with its own status", async () => {
  const setup = (raw: unknown, status: number) => {
    const auth = createAuthenticatedRequests({
      authority: () => ({ ...owner, sessionId: account, generation: 0 }),
      bootstrap: vi.fn(async () => ({
        account: { id: account, nickname: "player" },
        csrf: "proof",
        session_revision: account,
        providers: [],
      })),
      invalidated: vi.fn(),
    });
    return createDailyHttp(
      auth,
      vi.fn(async () => json(raw, status)),
    );
  };
  const attempt = "b0000000-0000-4000-8000-000000000001";
  const refused = setup({ code: "account_restricted", restriction }, 403);
  await expect(refused.start(owner, attempt)).rejects.toMatchObject({
    code: "account_restricted",
    restriction,
  });
  for (const [raw, status] of [
    [{ code: "account_restricted", restriction }, 409],
    [{ code: "account_restricted" }, 403],
  ] as const)
    await expect(
      setup(raw, status).start(owner, attempt),
    ).rejects.toMatchObject({ code: "unavailable" });
});
