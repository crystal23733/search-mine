/** Whether the console tab is in view, so automatic reads wait while nobody is looking. */
export interface Visibility {
  visible(): boolean;
  /** Called on every change; returns the way to stop. */
  subscribe(listener: () => void): () => void;
}

export function documentVisibility(document: Document): Visibility {
  return {
    visible: () => document.visibilityState !== "hidden",
    subscribe(listener) {
      document.addEventListener("visibilitychange", listener);
      return () => document.removeEventListener("visibilitychange", listener);
    },
  };
}
