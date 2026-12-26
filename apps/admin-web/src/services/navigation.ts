export interface Navigation {
  current(): URL;
  go(path: string): void;
  subscribe(listener: () => void): () => void;
}

export function createNavigation(browser: Window): Navigation {
  const listeners = new Set<() => void>();
  const publish = () => {
    for (const listener of listeners) listener();
  };
  browser.addEventListener("popstate", publish);
  return {
    current: () => new URL(browser.location.href),
    go: (path) => {
      browser.history.pushState(null, "", path);
      publish();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}
