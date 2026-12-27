import { expect, test } from "vitest";
import { LOCALES } from "./locale";
import { numberFormat } from "./number-format";

test("one formatter per language and options is built once and reused", () => {
  const percent = numberFormat("de", { style: "percent" });
  expect(numberFormat("de", { style: "percent" })).toBe(percent);
  expect(numberFormat("fr", { style: "percent" })).not.toBe(percent);
  expect(numberFormat("de")).not.toBe(percent);
  expect(
    numberFormat("de", { style: "percent", maximumFractionDigits: 1 }),
  ).not.toBe(percent);
});

test("the text is what Intl gives in each of the eight languages", () => {
  for (const locale of LOCALES) {
    for (const options of [
      undefined,
      { style: "percent" },
      { minimumIntegerDigits: 2 },
      { style: "unit", unit: "second", maximumFractionDigits: 3 },
    ] as const) {
      expect(numberFormat(locale, options).format(1234.5678)).toBe(
        new Intl.NumberFormat(locale, options).format(1234.5678),
      );
    }
  }
});
