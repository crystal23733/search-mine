export const art = (name: string) => `/art/signal-mines/${name}.webp`;

export const BOARD_TEXTURES = {
  closed: art("tile-closed"),
  open: art("tile-open"),
  flag: art("flag-yellow"),
  mine: art("mine"),
};
