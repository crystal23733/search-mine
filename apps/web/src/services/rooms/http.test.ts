// @vitest-environment node
import { expect, test, vi } from "vitest";
import { authTestPorts, TEST_ACCOUNT } from "../../../test/auth-ports";
import { createRoomsHttp } from "./http";

const roomId = "b0000000-0000-4000-8000-000000000001";
const card = {
  room_id: roomId,
  title: "Evening race",
  capacity: 4,
  members: 1,
  phase: "waiting",
  accepting: true,
};

function reply(payload: unknown, status = 200) {
  return new Response(JSON.stringify({ v: 2, server_time_ms: 1, payload }), {
    status,
    headers: { "content-type": "application/json" },
  });
}

test("public rooms omit credentials and reject private fields in a list", async () => {
  const { auth } = authTestPorts();
  const fetcher = vi.fn<typeof fetch>();
  const page = { rooms: [card], next: null };
  fetcher.mockResolvedValueOnce(reply({ type: "list", page }));
  const api = createRoomsHttp(auth, fetcher);
  const signal = new AbortController().signal;
  expect(await api.list(null, signal)).toEqual(page);
  expect(fetcher).toHaveBeenCalledWith(
    "/api/v2/rooms",
    expect.objectContaining({
      credentials: "omit",
      cache: "no-store",
      method: "POST",
    }),
  );
  fetcher.mockResolvedValueOnce(
    reply({
      type: "list",
      page: { ...page, rooms: [{ ...card, code: "ABCD2345" }] },
    }),
  );
  await expect(api.list(null, signal)).rejects.toMatchObject({
    code: "malformed",
  });
});

test("an authenticated room command carries proof and preserves explicit server errors", async () => {
  const { auth } = authTestPorts(TEST_ACCOUNT, true);
  await auth.refresh();
  const account = auth.read().account!;
  const fetcher = vi.fn<typeof fetch>();
  fetcher.mockResolvedValueOnce(reply({ type: "current", room: null }));
  fetcher.mockResolvedValueOnce(reply({ type: "error", error: "full" }, 409));
  fetcher.mockResolvedValueOnce(
    reply({ type: "error", error: "maintenance" }, 503),
  );
  fetcher.mockResolvedValueOnce(
    reply({ type: "error", error: "feature_disabled" }, 503),
  );
  const api = createRoomsHttp(auth, fetcher);
  const owner = { accountId: account.id, revision: auth.revision() };
  const signal = new AbortController().signal;
  expect(await api.command(owner, { type: "status" }, signal)).toBeNull();
  expect(fetcher.mock.calls[0][1]).toMatchObject({
    credentials: "same-origin",
    headers: { "x-liar-csrf": "fixture-memory-csrf" },
  });
  await expect(
    api.command(
      owner,
      {
        type: "join",
        request_id: roomId,
        entrance: { kind: "public", room_id: roomId },
      },
      signal,
    ),
  ).rejects.toMatchObject({ code: "full" });
  for (const code of ["maintenance", "feature_disabled"])
    await expect(
      api.command(
        owner,
        {
          type: "create",
          request_id: roomId,
          options: { title: "Room", capacity: 4, visibility: "public" },
        } as never,
        signal,
      ),
    ).rejects.toMatchObject({ code });
});

test("an operator's closing arrives as its own code and as a flag on the room", async () => {
  const { auth } = authTestPorts(TEST_ACCOUNT, true);
  await auth.refresh();
  const account = auth.read().account!;
  const room = {
    room_id: roomId,
    revision: "3",
    code: "ABCD2345",
    phase: "playing",
    expires_at_ms: null,
    options: { title: "Evening race", visibility: "public", capacity: 4 },
    own_seat: 0,
    host_seat: 0,
    members: [{ seat: 0, nickname: "Detective", ready: false, in_round: true }],
    round: { round_id: "b0000000-0000-4000-8000-000000000002", seat: 0 },
  };
  const fetcher = vi.fn<typeof fetch>();
  fetcher.mockResolvedValueOnce(
    reply({ type: "current", room: { ...room, closing: true } }),
  );
  fetcher.mockResolvedValueOnce(reply({ type: "current", room }));
  // The server mentions closing only while it is true.
  fetcher.mockResolvedValueOnce(
    reply({ type: "current", room: { ...room, closing: false } }),
  );
  fetcher.mockResolvedValueOnce(
    reply({ type: "error", error: "room_closed_by_operator" }, 409),
  );
  const api = createRoomsHttp(auth, fetcher);
  const owner = { accountId: account.id, revision: auth.revision() };
  const signal = new AbortController().signal;
  expect(await api.command(owner, { type: "status" }, signal)).toEqual({
    ...room,
    closing: true,
  });
  const plain = await api.command(owner, { type: "status" }, signal);
  expect(plain).toEqual(room);
  expect(plain).not.toHaveProperty("closing");
  await expect(
    api.command(owner, { type: "status" }, signal),
  ).rejects.toMatchObject({ code: "malformed" });
  await expect(
    api.command(owner, { type: "status" }, signal),
  ).rejects.toMatchObject({ code: "room_closed_by_operator" });
});
