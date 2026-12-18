# Design: translations

- **No library.** vue-i18n would work, but the apps need four things
  (lookup, placeholders, plurals, fallback); a 130-line core keeps the bundle
  small, has no CSP/eval questions in the Tauri webview and is shared with
  the website and plain Node scripts.
- **Typed messages.** `locales/en.ts` is the source; every other locale is
  typed as `Messages` (same keys, strings widened), so a missing or extra key
  is a type error. `t()` only accepts existing dotted keys; plural messages
  (`{ one, other, ... }`) go through `tn()` with `Intl.PluralRules`, which
  covers Arabic's six forms.
- **Reactivity.** `t()` reads the locale ref, so templates re-render on a
  switch without a plugin; components import `t` directly.
- **Detection.** saved choice (`localStorage['ai-disco.locale']`) →
  `navigator.languages` → English. In Tauri the webview reports the OS
  language.
- **Website.** Interface texts in `site/i18n/<lang>.json` (`ui`), page texts
  translated next to them (`content`): features by `id`, use cases and steps
  in the order of `content.json`. Untranslated fields fall back to English at
  runtime, but `scripts/site/i18n.mjs` fails the check. One page, language
  via `?lang=` (GitHub Pages has no server-side negotiation).
- **RTL.** `dir` on `<html>`; components use logical properties
  (`margin-inline-start`, `inset-inline-end`, `text-align: start/end`).
- **Not translated (yet).** Engine error strings, fixture profile names, the
  tour video and screenshots (captured with `locale: en-US`).
