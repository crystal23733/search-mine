export function unrequestedServiceCall(uri: string, site: string): boolean {
  const url = new URL(uri);
  if (
    url.origin === new URL(site).origin &&
    url.pathname === "/api/v1/auth/bootstrap" &&
    !url.search
  )
    return false;
  // The public, cookieless notice and switch read every page makes at start (#301).
  if (
    url.origin === new URL(site).origin &&
    url.pathname === "/api/v1/service-status" &&
    [...url.searchParams.keys()].join() === "locale"
  )
    return false;
  return /\/api\/|doubleclick|googlesyndication|accounts\.google\.com|appleid\.apple\.com|kauth\.kakao\.com|nid\.naver\.com/i.test(
    uri,
  );
}
