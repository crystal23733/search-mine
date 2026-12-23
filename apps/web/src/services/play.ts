/**
 * Whether a game is being played on this page: a board holds it during its countdown and
 * play. Notices stay away while it is held.
 */
export interface PlayPort {
  hold(): () => void;
  read(): boolean;
  subscribe(listener: () => void): () => void;
}

export function createPlay(): PlayPort {
  let holds = 0;
  const listeners = new Set<() => void>();
  const emit = () => {
    for (const listener of [...listeners]) listener();
  };
  return {
    hold() {
      let active = true;
      holds++;
      emit();
      return () => {
        if (!active) return;
        active = false;
        holds--;
        emit();
      };
    },
    read: () => holds > 0,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
