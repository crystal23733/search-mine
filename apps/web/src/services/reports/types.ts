import type {
  ReportContext,
  ReportError,
  RestrictionReason,
} from "@liar/protocol";
import type { RequestOwner } from "../auth/requests";

export class ReportFailure extends Error {
  constructor(
    public readonly code: Exclude<ReportError, "account_restricted">,
  ) {
    super(code);
  }
}

/** Sends one report. It resolves when the server took it in, a repeat included. */
export interface ReportPort {
  send(
    owner: RequestOwner,
    context: ReportContext,
    reason: RestrictionReason,
    signal: AbortSignal,
  ): Promise<void>;
}
