// @vitest-environment node
import { expect, test, vi } from "vitest";
import { createAuthHttp } from "./http";
import { PROVIDERS, AuthConnectionError, AuthError } from "./types";
import { createAuth } from "./session";
const account = {
  id: "a0000000-0000-4000-8000-000000000001",
  nickname: "player",
};
const bootstrap = {
  providers: PROVIDERS.map((p) => ({ provider: p.id, available: true })),
  account,
  session_revision: "b0000000-0000-4000-8000-000000000001",
  csrf: "fixture-memory-csrf",
};
const json = (value: unknown, status = 200) =>
  new Response(JSON.stringify(value), {
    status,
    headers: { "content-type": "application/json" },
  });

test("transport rejection and interrupted reads are classified separately from received invalid proofs", async () => {
  for (const fetcher of [
    vi.fn<typeof fetch>().mockRejectedValue(new TypeError("transport")),
    vi.fn<typeof fetch>().mockResolvedValue(
      new Response(
        new ReadableStream({
          start(controller) {
            controller.error(new TypeError("stream"));
          },
        }),
        { headers: { "content-type": "application/json" } },
      ),
    ),
  ]) {
    await expect(createAuthHttp(fetcher).bootstrap()).rejects.toBeInstanceOf(
      AuthConnectionError,
    );
  }
  for (const value of [
    json({ ...bootstrap, email: "unexpected" }),
    json({ code: "auth_required" }, 401),
  ]) {
    try {
      await createAuthHttp(
        vi.fn<typeof fetch>().mockResolvedValue(value),
      ).bootstrap();
      throw new Error("unexpected success");
    } catch (error) {
      expect(error).toBeInstanceOf(AuthError);
      expect(error).not.toBeInstanceOf(AuthConnectionError);
    }
  }
});
test("same-origin no-store requests send only minimal data and memory CSRF", async () => {
  const fetcher = vi
    .fn<typeof fetch>()
    .mockResolvedValueOnce(json(bootstrap))
    .mockResolvedValueOnce(
      json({
        authorize_url:
          "https://accounts.google.com/o/oauth2/v2/auth?state=fixture",
      }),
    )
    .mockResolvedValueOnce(json({ ...account, nickname: "é探偵" }));
  const http = createAuthHttp(fetcher);
  expect(await http.bootstrap()).toEqual(bootstrap);
  expect(
    await http.start(
      "google",
      "login",
      { locale: "ko", return_path: "friends" },
      bootstrap.csrf,
    ),
  ).toEqual({
    authorize_url: "https://accounts.google.com/o/oauth2/v2/auth?state=fixture",
  });
  expect(await http.nickname("e\u0301探偵", bootstrap.csrf)).toEqual({
    ...account,
    nickname: "é探偵",
  });
  expect(fetcher.mock.calls.map((c) => c[0])).toEqual([
    "/api/v1/auth/bootstrap",
    "/api/v1/auth/google/start",
    "/api/v1/me",
  ]);
  for (const [, init] of fetcher.mock.calls) {
    expect(init).toMatchObject({
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
    });
    expect(init?.signal).toBeInstanceOf(AbortSignal);
  }
  expect(JSON.parse(String(fetcher.mock.calls[1][1]?.body))).toEqual({
    locale: "ko",
    return_path: "friends",
  });
  expect(fetcher.mock.calls[2][1]?.method).toBe("PATCH");
  expect(
    new Headers(fetcher.mock.calls[1][1]?.headers).get("x-liar-csrf"),
  ).toBe(bootstrap.csrf);
});
test("unknown profile data, mismatched session authority and unsafe redirects never reach state", async () => {
  for (const body of [
    { ...bootstrap, email: "private@example.com" },
    { ...bootstrap, account: { ...account, subject: "raw" } },
    { ...bootstrap, session_revision: null },
  ]) {
    const http = createAuthHttp(
      vi.fn<typeof fetch>().mockResolvedValue(json(body)),
    );
    await expect(http.bootstrap()).rejects.toEqual(
      new AuthError("auth_unavailable"),
    );
  }
  for (const authorize_url of [
    "https://evil.example/",
    "javascript:alert(1)",
    "https://accounts.google.com@evil.example/o/oauth2/v2/auth",
    "https://accounts.google.com/o/oauth2/v2/auth#token",
  ]) {
    const http = createAuthHttp(
      vi.fn<typeof fetch>().mockResolvedValue(json({ authorize_url })),
    );
    await expect(
      http.start(
        "google",
        "login",
        { locale: "en", return_path: "home" },
        "csrf",
      ),
    ).rejects.toEqual(new AuthError("auth_unavailable"));
  }
});
test("stable errors and stalled fetch have bounded completion without echoing provider bodies", async () => {
  const unauthorized = createAuthHttp(
    vi
      .fn<typeof fetch>()
      .mockResolvedValue(json({ code: "auth_required" }, 401)),
  );
  await expect(unauthorized.nickname("Renamed", "csrf")).rejects.toEqual(
    new AuthError("auth_required"),
  );
  vi.useFakeTimers();
  try {
    const stalled = createAuthHttp(
      vi.fn<typeof fetch>(() => new Promise(() => {})),
    );
    const failure = expect(stalled.bootstrap()).rejects.toEqual(
      new AuthError("auth_unavailable"),
    );
    await vi.advanceTimersByTimeAsync(10000);
    await failure;
  } finally {
    vi.useRealTimers();
  }
});

test("a malformed reconciliation response revokes authority", async () => {
  let malformed = false;
  const fetcher = vi.fn<typeof fetch>(async (path) =>
    json(
      path === "/api/v1/me/identities"
        ? [{ provider: "google", linked_at: 1 }]
        : malformed
          ? { ...bootstrap, csrf: null }
          : bootstrap,
    ),
  );
  const auth = createAuth(createAuthHttp(fetcher));
  await auth.refresh();
  malformed = true;
  expect((await auth.nickname("Renamed", account.id)).ok).toBe(false);
  expect(auth.connected()).toBe(false);
});

test("oversized responses are cancelled before the full body is consumed", async () => {
  let cancelled = false,
    pulls = 0;
  const stream = new ReadableStream<Uint8Array>({
    pull(controller) {
      pulls++;
      controller.enqueue(new Uint8Array(20000));
      if (pulls === 10) controller.close();
    },
    cancel() {
      cancelled = true;
    },
  });
  const http = createAuthHttp(
    vi.fn<typeof fetch>().mockResolvedValue(
      new Response(stream, {
        headers: { "content-type": "application/json" },
      }),
    ),
  );
  await expect(http.bootstrap()).rejects.toEqual(
    new AuthError("auth_unavailable"),
  );
  expect(cancelled).toBe(true);
  expect(pulls).toBeLessThanOrEqual(5);
});

test("a received answer that cannot be read is final, while a read cut short may be retried", async () => {
  const answer = (body: BodyInit, type = "application/json") =>
    vi
      .fn<typeof fetch>()
      .mockResolvedValue(
        new Response(body, { headers: { "content-type": type } }),
      );
  for (const fetcher of [
    answer("{not json"),
    answer(new Uint8Array([0x7b, 0xff, 0x7d])),
    answer(JSON.stringify(bootstrap), "text/html"),
    answer(JSON.stringify({ pad: "x".repeat(70000) })),
  ]) {
    const error = await createAuthHttp(fetcher)
      .bootstrap()
      .then(() => new Error("unexpected success"))
      .catch((caught: unknown) => caught);
    expect(error).toEqual(new AuthError("auth_unavailable"));
    expect(error).not.toBeInstanceOf(AuthConnectionError);
  }
  // As fetch does: aborting the request errors the body being read.
  const caller = new AbortController();
  let body!: ReadableStreamDefaultController<Uint8Array>;
  const stalled = new ReadableStream<Uint8Array>({
    start(controller) {
      body = controller;
      controller.enqueue(new TextEncoder().encode('{"v":'));
    },
  });
  const reading = createAuthHttp(
    vi.fn<typeof fetch>().mockImplementation(async (_, init) => {
      init?.signal?.addEventListener("abort", () =>
        body.error(new DOMException("aborted", "AbortError")),
      );
      return new Response(stalled, {
        headers: { "content-type": "application/json" },
      });
    }),
  ).bootstrap(caller.signal);
  await new Promise((resolve) => setTimeout(resolve, 0));
  caller.abort();
  await expect(reading).rejects.toBeInstanceOf(AuthConnectionError);
});
