import { expect, it } from "vitest";
import { dropWoff, woff2Only } from "../woff2-only";

const face = (src: string) =>
  `@font-face {\n  font-family: 'IBM Plex Sans KR';\n  src: ${src};\n  unicode-range: U+f9ca-fa0b;\n}\n`;

it("keeps the woff2 file of each face and drops its woff copy", () => {
  expect(
    dropWoff(
      face(
        "url(./files/a-400.woff2) format('woff2'), url(./files/a-400.woff) format('woff')",
      ) +
        face(
          'url("./files/b-700.woff2") format("woff2"), url("./files/b-700.woff") format("woff")',
        ),
    ),
  ).toBe(
    face("url(./files/a-400.woff2) format('woff2')") +
      face('url("./files/b-700.woff2") format("woff2")'),
  );
});

it("changes only Fontsource style sheets", () => {
  const plugin = woff2Only();
  const transform = plugin.transform as (
    code: string,
    id: string,
  ) => { code: string } | undefined;
  const css = face(
    "url(./files/a.woff2) format('woff2'), url(./files/a.woff) format('woff')",
  );
  expect(
    transform(
      css,
      "/repo/node_modules/@fontsource/jetbrains-mono/latin-400.css",
    )?.code,
  ).toBe(face("url(./files/a.woff2) format('woff2')"));
  expect(transform(css, "/repo/apps/admin-web/src/styles.css")).toBeUndefined();
  expect(plugin.enforce).toBe("pre");
});
