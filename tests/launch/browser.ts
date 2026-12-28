import { createBrowserAuth as createAuth } from "../../apps/web/src/services/auth/browser";
import { decodeStart } from "../../apps/web/src/services/auth/decode";
import { AuthError, PROVIDERS } from "../../apps/web/src/services/auth/types";

// Only the manual test build imports this adapter.
export function createBrowserAuth(...args: Parameters<typeof createAuth>) {
  const [browser] = args;
  const session = createAuth(...args);
  const banner = browser.document.createElement("div");
  banner.textContent = "내부망 테스트 · 모의 로그인";
  banner.setAttribute("role", "status");
  Object.assign(banner.style, {
    position: "fixed",
    bottom: "6px",
    right: "6px",
    zIndex: "2147483647",
    background: "#78350f",
    color: "#fff",
    padding: "5px 9px",
    borderRadius: "6px",
    pointerEvents: "none",
  });
  browser.document.body.append(banner);
  session.effects.redirect = (url) => {
    const provider = PROVIDERS.find((p) => url.startsWith(p.origin));
    if (!provider) throw new AuthError("auth_invalid");
    const auth = new URL(
      decodeStart({ authorize_url: url }, provider.id).authorize_url,
    );
    const state = auth.searchParams.get("state");
    const code = auth.searchParams.get("lan_test_code");
    const path = `/api/v1/auth/${provider.id}/callback`;
    if (
      !state ||
      !code ||
      auth.searchParams.get("redirect_uri") !== browser.location.origin + path
    )
      throw new AuthError("auth_invalid");
    const callback = new URL(path, browser.location.origin);
    callback.searchParams.set("state", state);
    callback.searchParams.set("code", code);
    if (provider.id === "google")
      callback.searchParams.set("iss", provider.origin);
    browser.location.assign(callback.href);
  };
  return session;
}
