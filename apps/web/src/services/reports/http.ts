import {
  MAX_REPORT_BYTES,
  REPORT_PROTOCOL_VERSION,
  type ReportError,
} from "@liar/protocol";
import type { AuthenticatedRequests } from "../auth/requests";
import { AuthError } from "../auth/types";
import { readJsonResponse } from "../json-response";
import { AccountRestricted, decodeRestriction } from "../restriction";
import { int, one, struct } from "../wire-decode";
import { ReportFailure, type ReportPort } from "./types";

const ERRORS = [
  "malformed",
  "unsupported_version",
  "unauthorized",
  "forbidden",
  "not_found",
  "report_limit",
  "rate_limited",
  "feature_disabled",
  "unavailable",
] as const satisfies readonly ReportError[];
const decodeAccepted = struct({ v: int() });
const decodeError = struct({ error: one(...ERRORS) });
const decodeRestricted = struct({
  error: one("account_restricted"),
  restriction: decodeRestriction,
});

export function createReportsHttp(
  auth: AuthenticatedRequests,
  fetcher: typeof fetch,
): ReportPort {
  return {
    send(owner, context, reason, signal) {
      return auth.execute(
        owner,
        async ({ csrf, signal: scoped }) => {
          let response: Response;
          try {
            response = await fetcher("/api/v2/reports", {
              method: "POST",
              cache: "no-store",
              redirect: "error",
              signal: scoped,
              credentials: "same-origin",
              headers: {
                "content-type": "application/json",
                "x-liar-csrf": csrf,
              },
              body: JSON.stringify({
                v: REPORT_PROTOCOL_VERSION,
                context,
                reason,
              }),
            });
          } catch {
            throw new ReportFailure("unavailable");
          }
          let body: unknown;
          try {
            // Every answer, a suspension included, is smaller than the largest report.
            body = await readJsonResponse(response, scoped, MAX_REPORT_BYTES);
          } catch {
            throw new ReportFailure("unavailable");
          }
          if (response.status === 202) {
            if (read(decodeAccepted, body)?.v === REPORT_PROTOCOL_VERSION)
              return;
            throw new ReportFailure("unavailable");
          }
          const restricted = read(decodeRestricted, body);
          if (response.status === 403 && restricted)
            throw new AccountRestricted(restricted.restriction);
          const refused = read(decodeError, body)?.error;
          if (refused === "unauthorized" && response.status === 401)
            throw new AuthError("auth_required");
          throw new ReportFailure(
            refused && response.status >= 400 ? refused : "unavailable",
          );
        },
        signal,
      );
    },
  };
}

function read<T>(decode: (value: unknown) => T, value: unknown): T | null {
  try {
    return decode(value);
  } catch {
    return null;
  }
}
