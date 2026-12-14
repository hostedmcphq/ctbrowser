// The chrome's text in 13 languages (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 1): the
// app hands over ui/i18n/<locale>.json (tool/make_desktop_strings.py, from Android's strings.xml) once,
// before anything is drawn. Places are {1}, {2}; a plural is `key` (other) plus `key.<category>`.

let locale = "en";
let strings: Record<string, string> = {};
let rules = new Intl.PluralRules("en");

export function setStrings(tag: string, map: Record<string, string>): void {
  locale = tag;
  strings = map;
  rules = new Intl.PluralRules(tag);
}

/** The locale in use (`en`, `id`, `es-419`, …). */
export function lang(): string {
  return locale;
}

function fill(text: string, args: (string | number)[]): string {
  return text.replace(/\{(\d+)\}/g, (place, n: string) => {
    const arg = args[Number(n) - 1];
    return arg === undefined ? place : String(arg);
  });
}

/** The text of `key` with its places filled; the key itself when it is unknown. */
export function t(key: string, ...args: (string | number)[]): string {
  const text = strings[key];
  return text === undefined ? key : fill(text, args);
}

/** The plural form of `key` for `n`; `{1}` is `n` unless `args` are given. */
export function plural(key: string, n: number, ...args: (string | number)[]): string {
  const text = strings[`${key}.${rules.select(n)}`] ?? strings[key];
  return text === undefined ? key : fill(text, args.length > 0 ? args : [n]);
}
