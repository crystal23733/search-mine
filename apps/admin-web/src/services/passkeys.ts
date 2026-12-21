/** The browser's part of a passkey ceremony. The server checks every answer. */
export interface Passkeys {
  supported(): boolean;
  create(options: unknown): Promise<unknown>;
  get(options: unknown): Promise<unknown>;
}

export type PasskeyProblem = "cancelled" | "already_registered" | "unsupported";
export class PasskeyFailure extends Error {
  constructor(readonly problem: PasskeyProblem) {
    super(problem);
  }
}

interface ServerOptions<T> {
  publicKey: T;
}

export function createPasskeys(browser: Window & typeof globalThis): Passkeys {
  const supported = () =>
    typeof browser.PublicKeyCredential === "function" &&
    typeof browser.PublicKeyCredential.parseCreationOptionsFromJSON ===
      "function" &&
    typeof browser.PublicKeyCredential.parseRequestOptionsFromJSON ===
      "function";

  async function ceremony(
    ask: () => Promise<Credential | null>,
  ): Promise<unknown> {
    if (!supported()) throw new PasskeyFailure("unsupported");
    try {
      const credential = await ask();
      if (!credential) throw new PasskeyFailure("cancelled");
      return (credential as PublicKeyCredential).toJSON();
    } catch (error) {
      if (error instanceof PasskeyFailure) throw error;
      const { name } = error as DOMException;
      if (name === "InvalidStateError")
        throw new PasskeyFailure("already_registered");
      if (name === "NotSupportedError") throw new PasskeyFailure("unsupported");
      // Browsers report refusal, dismissal and timeout with the same error on purpose.
      throw new PasskeyFailure("cancelled");
    }
  }

  return {
    supported,
    create: (options) =>
      ceremony(() =>
        browser.navigator.credentials.create({
          publicKey: browser.PublicKeyCredential.parseCreationOptionsFromJSON(
            (options as ServerOptions<PublicKeyCredentialCreationOptionsJSON>)
              .publicKey,
          ),
        }),
      ),
    get: (options) =>
      ceremony(() =>
        browser.navigator.credentials.get({
          publicKey: browser.PublicKeyCredential.parseRequestOptionsFromJSON(
            (options as ServerOptions<PublicKeyCredentialRequestOptionsJSON>)
              .publicKey,
          ),
        }),
      ),
  };
}
