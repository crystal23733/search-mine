// @vitest-environment node
import { expect, test } from "vitest";
import { JsonResponseFailure, readJsonResponse } from "./json-response";

const typed = (body: BodyInit | null, type = "application/json") =>
  new Response(body, { headers: { "content-type": type } });
const failure = async (
  response: Response,
  signal = new AbortController().signal,
  max = 64,
) => {
  try {
    await readJsonResponse(response, signal, max);
  } catch (error) {
    expect(error).toBeInstanceOf(JsonResponseFailure);
    return (error as JsonResponseFailure).code;
  }
  throw new Error("unexpected success");
};

test("a JSON body within the limit is read, whatever the charset parameter", async () => {
  expect(
    await readJsonResponse(
      typed('{"v":1}', "Application/JSON; charset=utf-8"),
      new AbortController().signal,
      64,
    ),
  ).toEqual({ v: 1 });
});

test("every refusal is a JsonResponseFailure that says why", async () => {
  expect(await failure(typed("{}", "text/html"))).toBe("unavailable");
  expect(await failure(typed(null))).toBe("unavailable");
  expect(await failure(typed(JSON.stringify({ pad: "x".repeat(100) })))).toBe(
    "malformed",
  );
  expect(await failure(typed("{not json"))).toBe("malformed");
  expect(await failure(typed(new Uint8Array([0x7b, 0xff, 0x7d])))).toBe(
    "malformed",
  );
  const aborted = new AbortController();
  aborted.abort();
  expect(await failure(typed("{}"), aborted.signal)).toBe("cancelled");
});

test("a body that breaks off while being read is interrupted, not malformed", async () => {
  const broken = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new TextEncoder().encode('{"v":'));
      controller.error(new TypeError("connection reset"));
    },
  });
  expect(await failure(typed(broken))).toBe("interrupted");
});
