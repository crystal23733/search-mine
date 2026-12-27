import type { Plugin } from "vite";

/** Removes the woff copy Fontsource lists after each woff2 file. */
export const dropWoff = (css: string) =>
  css.replace(
    /,\s*url\(\s*(["']?)[^)"']*\.woff\1\s*\)\s*format\(\s*(["']?)woff\2\s*\)/g,
    "",
  );

/**
 * Every browser that can use passkeys reads woff2, so the console builds no woff files
 * (#339). Running before Vite's CSS step keeps the dropped files out of the build.
 */
export function woff2Only(): Plugin {
  return {
    name: "liar-woff2-only",
    enforce: "pre",
    transform(code, id) {
      if (!/[\\/]@fontsource[\\/][^?]+\.css(\?|$)/.test(id)) return undefined;
      return { code: dropWoff(code), map: null };
    },
  };
}
