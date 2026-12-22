/** The last six characters are the ones a later confirmation asks for, so they stand out. */
export function MatchId({ id }: { id: string }) {
  return (
    <span class="match-id mono" title={id}>
      <span class="match-id__head">{id.slice(0, 8)}…</span>
      <mark>{id.slice(-6)}</mark>
    </span>
  );
}
export const lastSix = (id: string) => id.slice(-6);
