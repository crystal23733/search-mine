/**
 * Number formatters kept per language and options. Building an `Intl.NumberFormat` costs far
 * more than using one, and screens with a clock draw again every second. The option sets are
 * the few written in the screens, so the table stays small.
 */
const formatters = new Map<string, Intl.NumberFormat>();

export function numberFormat(
  locale: string,
  options?: Intl.NumberFormatOptions,
): Intl.NumberFormat {
  const key = options ? `${locale} ${JSON.stringify(options)}` : locale;
  let format = formatters.get(key);
  if (!format) {
    format = new Intl.NumberFormat(locale, options);
    formatters.set(key, format);
  }
  return format;
}
