import { describe, expect, it, vi } from "vitest";
import { AdminFailure } from "../src/services/api";
import { createHttpApi } from "../src/services/http-api";

const reply = (status: number, body?: unknown) =>
  new Response(body === undefined ? null : JSON.stringify(body), { status });

function connect(...replies: (Response | Error)[]) {
  const fetch = vi.fn(async (_url: string, _request: RequestInit) => {
    const next = replies.shift();
    if (!next) throw new Error("Unexpected request");
    if (next instanceof Error) throw next;
    return next;
  });
  const pause = vi.fn(async () => undefined);
  const onSignedOut = vi.fn();
  const api = createHttpApi({
    fetch: fetch as unknown as typeof globalThis.fetch,
    pause,
    onSignedOut,
  });
  const sent = (index = 0) => {
    const [url, request] = fetch.mock.calls[index]!;
    return {
      url,
      method: request.method,
      headers: request.headers,
      body: request.body,
    };
  };
  return { api, fetch, pause, onSignedOut, sent };
}

describe("operator API requests", () => {
  it("marks every request as coming from this page and keeps it on this origin", async () => {
    const { api, fetch, sent } = connect(reply(204));
    await api.changeRole("a/b", { role: "viewer", revision: 3 });
    expect(sent()).toEqual({
      url: "/api/operators/a%2Fb/role",
      method: "POST",
      headers: { "x-liar-admin": "1", "content-type": "application/json" },
      body: '{"role":"viewer","revision":3}',
    });
    expect(fetch.mock.calls[0]![1]).toMatchObject({
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
    });
  });

  it("opens an enrollment without reading a reply, and names whom an invitation brings back", async () => {
    const invitation = { code: "c", role: "viewer", expires_at: 1 };
    const { api, sent } = connect(
      reply(204),
      reply(200, invitation),
      reply(200, invitation),
    );
    await expect(api.redeemInvitation("c")).resolves.toBeUndefined();
    expect(sent(0).body).toBe('{"code":"c"}');
    await api.invite("viewer");
    expect(sent(1).body).toBe('{"role":"viewer"}');
    await api.invite("viewer", "o");
    expect(sent(2).body).toBe('{"role":"viewer","returning_operator_id":"o"}');
  });

  it("marks only automatic checks as background work", async () => {
    const { api, sent } = connect(reply(200, {}), reply(200, {}));
    await api.session(true);
    await api.session();
    expect(sent(0).headers).toHaveProperty("x-liar-admin-background", "1");
    expect(sent(1).headers).not.toHaveProperty("x-liar-admin-background");
  });

  it("sends only the filters that were chosen", async () => {
    const page = { events: [], next_before: null };
    const { api, sent } = connect(
      reply(200, page),
      reply(200, page),
      reply(200, {}),
    );
    await api.audit({ operator: undefined, action: "login.denied", from: 0 });
    await api.audit({});
    await api.reconciliation();
    expect(sent(0).url).toBe("/api/audit?action=login.denied&from=0");
    expect(sent(1).url).toBe("/api/audit");
    expect(sent(2).url).toBe("/api/audit/reconciliation");
    expect(sent(2).method).toBe("GET");
  });

  it("asks for open reports unless another status, a reason or a page is chosen", async () => {
    const { api, sent } = connect(reply(200, {}), reply(200, {}));
    await api.reports({});
    await api.reports({
      status: "all",
      reason: "abusive_play",
      after: "1800000000:a&b",
    });
    expect(sent(0).url).toBe("/api/reports");
    expect(sent(1).url).toBe(
      "/api/reports?status=all&reason=abusive_play&after=1800000000%3Aa%26b",
    );
  });

  it("reads the game with encoded values, and refreshes only live views in the background", async () => {
    const replies = Array.from({ length: 12 }, () => reply(200, {}));
    const { api, sent } = connect(...replies);
    await api.dashboard(true);
    await api.dashboard();
    await api.jobs();
    await api.search("a b&c", "x/y");
    await api.search("밤하");
    await api.account("a/b");
    await api.matchDetail("m?1");
    await api.dailies();
    await api.dailyRecords("2026-12-22:v1:b");
    await api.liveRooms(undefined, true);
    await api.liveMatches("c&d");
    await api.reportSummary(true);
    expect(Array.from({ length: 12 }, (_, index) => sent(index).url)).toEqual([
      "/api/dashboard",
      "/api/dashboard",
      "/api/jobs",
      "/api/search?q=a+b%26c&after=x%2Fy",
      "/api/search?q=%EB%B0%A4%ED%95%98",
      "/api/accounts/a%2Fb",
      "/api/matches/m%3F1",
      "/api/dailies",
      "/api/dailies/2026-12-22%3Av1%3Ab/records",
      "/api/live/rooms",
      "/api/live/matches?cursor=c%26d",
      "/api/reports/summary",
    ]);
    const background = (index: number) =>
      (sent(index).headers as Record<string, string>)[
        "x-liar-admin-background"
      ];
    expect([0, 1, 9, 10, 11].map(background)).toEqual([
      "1",
      undefined,
      "1",
      undefined,
      "1",
    ]);
    expect(sent(0).method).toBe("GET");
  });

  it("asks again once after a burst, and never repeats a change", async () => {
    const limited = () => reply(429, { error: "rate_limited" });
    const read = connect(limited(), reply(200, []));
    await expect(read.api.operators()).resolves.toEqual([]);
    expect(read.pause).toHaveBeenCalledTimes(1);

    const passkey = connect(limited(), reply(204));
    await passkey.api.reauthenticate("answer");
    expect(passkey.sent(1)).toEqual(passkey.sent(0));

    const twice = connect(limited(), limited());
    await expect(twice.api.sessions()).rejects.toMatchObject({
      code: "rate_limited",
    });

    const change = connect(limited());
    await expect(change.api.disable("x", 1)).rejects.toMatchObject({
      code: "rate_limited",
    });
    expect(change.fetch).toHaveBeenCalledTimes(1);
  });

  it("posts a command once, even after a burst or a silent game server", async () => {
    const submission = {
      command_key: "k",
      command: {
        kind: "sanction_lift" as const,
        sanction_id: "s",
        reason: "early_release" as const,
      },
      memo: null,
      confirmation: null,
    };
    const done = connect(reply(200, { result: "applied", result_ref: "s" }));
    await expect(done.api.command(submission)).resolves.toEqual({
      result: "applied",
      result_ref: "s",
    });
    expect(`${done.sent().method} ${done.sent().url}`).toBe(
      "POST /api/commands",
    );
    expect(JSON.parse(done.sent().body as string)).toEqual(submission);
    for (const [status, error] of [
      [429, "rate_limited"],
      [503, "live_unavailable"],
      [400, "confirmation_mismatch"],
    ] as const) {
      const refused = connect(reply(status, { error }));
      await expect(refused.api.command(submission)).rejects.toMatchObject({
        code: error,
      });
      expect(refused.fetch).toHaveBeenCalledTimes(1);
    }
  });

  it("reports a refused session once, with the failure", async () => {
    const { api, onSignedOut } = connect(
      reply(401, { error: "unauthenticated" }),
    );
    await expect(api.operators()).rejects.toMatchObject({
      code: "unauthenticated",
    });
    expect(onSignedOut).toHaveBeenCalledTimes(1);
  });

  it("keeps a recovery check apart from an outage", async () => {
    const { api, onSignedOut } = connect(reply(423, { error: "quarantined" }));
    const error = await api.operators().catch((reason: unknown) => reason);
    expect(error).toMatchObject({ code: "quarantined" });
    expect(onSignedOut).not.toHaveBeenCalled();
  });

  it("tells a silent game server apart from its own outage", async () => {
    const { api, onSignedOut } = connect(
      reply(503, { error: "live_unavailable" }),
    );
    const error = await api.operators().catch((reason: unknown) => reason);
    expect(error).toMatchObject({ code: "live_unavailable" });
    expect(onSignedOut).not.toHaveBeenCalled();
  });

  it("treats anything it cannot understand as an outage", async () => {
    for (const answer of [
      new TypeError("offline"),
      reply(502),
      reply(400, { error: "toString" }),
      new Response("<html>", { status: 200 }),
    ]) {
      const { api, onSignedOut } = connect(answer);
      const error = await api.operators().catch((reason: unknown) => reason);
      expect(error).toBeInstanceOf(AdminFailure);
      expect(error).toMatchObject({ code: "unavailable" });
      expect(onSignedOut).not.toHaveBeenCalled();
    }
  });

  it("reaches each address with the method the server expects", async () => {
    const json = () => reply(200, { options: "question", events: [] });
    const calls: [
      string,
      (api: ReturnType<typeof createHttpApi>) => Promise<unknown>,
    ][] = [
      ["GET /api/entry", (api) => api.entry()],
      ["POST /api/auth/invitations/redeem", (api) => api.redeemInvitation("c")],
      [
        "POST /api/auth/passkey/assert/options",
        (api) => api.assertionOptions(),
      ],
      ["POST /api/auth/passkey/assert", (api) => api.signIn("c")],
      [
        "POST /api/auth/passkey/register/options",
        (api) => api.enrollmentOptions("n"),
      ],
      [
        "POST /api/auth/passkey/register",
        (api) =>
          api.enroll({
            display_name: "n",
            passkey_label: "l",
            credential: "c",
          }),
      ],
      ["POST /api/auth/logout", (api) => api.signOut()],
      ["POST /api/auth/reauth/options", (api) => api.reauthOptions()],
      ["GET /api/me/passkeys", (api) => api.passkeys()],
      ["POST /api/me/passkeys/options", (api) => api.passkeyOptions()],
      [
        "POST /api/me/passkeys",
        (api) => api.addPasskey({ label: "l", credential: "c" }),
      ],
      ["DELETE /api/me/passkeys/p", (api) => api.removePasskey("p")],
      ["GET /api/me/sessions", (api) => api.sessions()],
      ["DELETE /api/me/sessions/s", (api) => api.revokeSession("s")],
      ["POST /api/operators/invitations", (api) => api.invite("viewer")],
      ["POST /api/operators/o/disable", (api) => api.disable("o", 1)],
    ];
    for (const [expected, call] of calls) {
      const { api, sent } = connect(json());
      await call(api);
      expect(`${sent().method} ${sent().url}`).toBe(expected);
    }
  });
});
