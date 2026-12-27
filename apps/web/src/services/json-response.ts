import { MAX_OUTPUT_BYTES } from "@liar/protocol";
/**
 * Why a JSON answer could not be read: `unavailable` when it is not a JSON answer at all,
 * `malformed` when it is too large or not valid UTF-8 JSON, `cancelled` when the caller gave
 * up, and `interrupted` when the body broke off while being read (worth trying again).
 */
export class JsonResponseFailure extends Error {
  constructor(
    public readonly code:
      "unavailable" | "cancelled" | "malformed" | "interrupted",
  ) {
    super(code);
  }
}
export async function readJsonResponse(
  response: Response,
  signal: AbortSignal,
  maxBytes = MAX_OUTPUT_BYTES,
): Promise<unknown> {
  if (
    response.redirected ||
    response.headers.get("content-type")?.toLowerCase().split(";")[0].trim() !==
      "application/json" ||
    !response.body
  )
    throw new JsonResponseFailure("unavailable");
  const reader = response.body.getReader(),
    chunks: Uint8Array[] = [];
  let size = 0;
  const abort = () => {
    void reader.cancel().catch(() => {});
  };
  signal.addEventListener("abort", abort, { once: true });
  try {
    if (signal.aborted) throw new JsonResponseFailure("cancelled");
    for (;;) {
      const part = await reader.read().catch(() => {
        throw new JsonResponseFailure(
          signal.aborted ? "cancelled" : "interrupted",
        );
      });
      if (signal.aborted) throw new JsonResponseFailure("cancelled");
      if (part.done) break;
      size += part.value.byteLength;
      if (size > maxBytes) {
        await reader.cancel();
        throw new JsonResponseFailure("malformed");
      }
      chunks.push(part.value);
    }
    const bytes = new Uint8Array(size);
    let offset = 0;
    for (const part of chunks) {
      bytes.set(part, offset);
      offset += part.byteLength;
    }
    try {
      return JSON.parse(
        new TextDecoder("utf-8", { fatal: true }).decode(bytes),
      );
    } catch {
      throw new JsonResponseFailure("malformed");
    }
  } finally {
    signal.removeEventListener("abort", abort);
    reader.releaseLock();
  }
}
