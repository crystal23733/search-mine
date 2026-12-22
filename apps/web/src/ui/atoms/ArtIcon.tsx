import { art } from "../../board/art";

export function ArtIcon({
  name,
  class: className = "",
}: {
  name: string;
  class?: string;
}) {
  return (
    <img
      class={`art-icon ${className}`}
      src={art(name)}
      alt=""
      aria-hidden="true"
      onError={(event) => {
        event.currentTarget.hidden = true;
      }}
    />
  );
}
