import { Icon } from "../atoms/Icon";

export function Brand({ size = 24 }: { size?: number }) {
  return (
    <div class="brand">
      <Icon name="mark" size={size} />
      <div class="brand__text">
        <span class="brand__name">Liar Minesweeper</span>
        <span class="brand__scope">OPERATOR CONSOLE</span>
      </div>
    </div>
  );
}
