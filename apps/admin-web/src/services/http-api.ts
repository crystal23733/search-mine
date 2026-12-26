import {
  BACKGROUND_HEADER,
  REQUEST_HEADER,
  type AdminErrorCode,
  type AdminErrorView,
  type PasskeyOptions,
} from "@liar/admin-protocol";
import { AdminFailure, type AdminApi } from "./api";

const TIMEOUT = 15_000;
/** The server counts reads and passkey steps per second. */
const BURST = 1_100;

const CODES: Record<AdminErrorCode, true> = {
  invalid: true,
  unauthenticated: true,
  forbidden: true,
  reauth_required: true,
  not_found: true,
  conflict: true,
  last_owner: true,
  limit_reached: true,
  invitation_invalid: true,
  passkey_rejected: true,
  rate_limited: true,
  confirmation_mismatch: true,
  quarantined: true,
  live_unavailable: true,
  unavailable: true,
};

async function failure(response: Response): Promise<AdminFailure> {
  const view = (await response
    .json()
    .catch(() => null)) as Partial<AdminErrorView> | null;
  const code = view?.error;
  return new AdminFailure(
    code && Object.hasOwn(CODES, code) ? code : "unavailable",
  );
}

export interface HttpApiOptions {
  fetch?: typeof fetch;
  pause?(milliseconds: number): Promise<void>;
  /** Called whenever the server no longer accepts this browser's session. */
  onSignedOut(): void;
}

export function createHttpApi(options: HttpApiOptions): AdminApi {
  const send = options.fetch ?? ((...request) => fetch(...request));
  const pause =
    options.pause ??
    ((milliseconds) => new Promise((done) => setTimeout(done, milliseconds)));

  async function once(
    method: string,
    path: string,
    body?: unknown,
    background = false,
  ) {
    const headers: Record<string, string> = { [REQUEST_HEADER]: "1" };
    if (background) headers[BACKGROUND_HEADER] = "1";
    if (body !== undefined) headers["content-type"] = "application/json";
    let response: Response;
    try {
      response = await send(`/api${path}`, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
        signal: AbortSignal.timeout(TIMEOUT),
      });
    } catch {
      throw new AdminFailure("unavailable");
    }
    if (response.ok) return response;
    const error = await failure(response);
    if (error.code === "unauthenticated") options.onSignedOut();
    throw error;
  }

  /**
   * Asks once more after a burst. That is safe even for a passkey answer, because the limit
   * is checked before the server looks at the request.
   */
  async function patient(...request: Parameters<typeof once>) {
    try {
      return await once(...request);
    } catch (error) {
      if (!(error instanceof AdminFailure) || error.code !== "rate_limited")
        throw error;
      await pause(BURST);
      return once(...request);
    }
  }
  async function json<T>(response: Response): Promise<T> {
    try {
      return (await response.json()) as T;
    } catch {
      throw new AdminFailure("unavailable");
    }
  }
  const read = async <T>(path: string, background = false) =>
    json<T>(await patient("GET", path, undefined, background));
  const post = async <T>(path: string, body?: unknown) =>
    json<T>(await once("POST", path, body));
  const command = async (
    method: "POST" | "DELETE",
    path: string,
    body?: unknown,
  ) => {
    await once(method, path, body);
  };
  const ceremony = async (path: string, body?: unknown) =>
    (await json<PasskeyOptions>(await patient("POST", path, body))).options;
  const id = encodeURIComponent;
  const page = (cursor?: string) =>
    cursor === undefined ? "" : `?${new URLSearchParams({ cursor })}`;

  return {
    entry: () => read("/entry"),
    redeemInvitation: (code) =>
      command("POST", "/auth/invitations/redeem", { code }),
    assertionOptions: () => ceremony("/auth/passkey/assert/options"),
    signIn: (credential) =>
      command("POST", "/auth/passkey/assert", { credential }),
    enrollmentOptions: (display_name) =>
      ceremony("/auth/passkey/register/options", { display_name }),
    enroll: (input) => command("POST", "/auth/passkey/register", input),

    session: (background) => read("/session", background),
    signOut: () => command("POST", "/auth/logout"),
    reauthOptions: () => ceremony("/auth/reauth/options"),
    reauthenticate: async (credential) => {
      await patient("POST", "/auth/reauth", { credential });
    },
    passkeys: () => read("/me/passkeys"),
    passkeyOptions: () => ceremony("/me/passkeys/options"),
    addPasskey: (input) => command("POST", "/me/passkeys", input),
    removePasskey: (passkey) =>
      command("DELETE", `/me/passkeys/${id(passkey)}`),
    sessions: () => read("/me/sessions"),
    revokeSession: (session) =>
      command("DELETE", `/me/sessions/${id(session)}`),

    operators: () => read("/operators"),
    invite: (role, returning) =>
      post(
        "/operators/invitations",
        returning === undefined
          ? { role }
          : { role, returning_operator_id: returning },
      ),
    changeRole: (operator, input) =>
      command("POST", `/operators/${id(operator)}/role`, input),
    disable: (operator, revision) =>
      command("POST", `/operators/${id(operator)}/disable`, { revision }),

    reconciliation: () => read("/audit/reconciliation"),
    audit: (filter) => {
      const query = new URLSearchParams();
      for (const [name, value] of Object.entries(filter))
        if (value !== undefined) query.set(name, String(value));
      return read(`/audit${query.size ? `?${query}` : ""}`);
    },

    dashboard: (background) => read("/dashboard", background),
    jobs: () => read("/jobs"),
    service: (background) => read("/service", background),
    search: (q, after) => {
      const query = new URLSearchParams({ q });
      if (after !== undefined) query.set("after", after);
      return read(`/search?${query}`);
    },
    reports: (filter) => {
      const query = new URLSearchParams();
      for (const [name, value] of Object.entries(filter))
        if (value !== undefined) query.set(name, value);
      return read(`/reports${query.size ? `?${query}` : ""}`);
    },
    account: (account) => read(`/accounts/${id(account)}`),
    matchDetail: (match) => read(`/matches/${id(match)}`),
    dailies: () => read("/dailies"),
    dailyRecords: (daily) => read(`/dailies/${id(daily)}/records`),
    reportSummary: (background) => read("/reports/summary", background),
    liveRooms: (cursor, background) =>
      read(`/live/rooms${page(cursor)}`, background),
    liveMatches: (cursor, background) =>
      read(`/live/matches${page(cursor)}`, background),

    command: (submission) => post("/commands", submission),
  };
}
