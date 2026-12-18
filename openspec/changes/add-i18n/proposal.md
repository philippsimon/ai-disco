# Proposal: Translations for the apps and the website

## Why

The owner wants AI Disco and its website offered in German, French,
Spanish, Brazilian Portuguese, Italian and Arabic besides English. Parties
happen in every language, and guests use their own phones.

## What Changes

- A small shared translation core (`src/shared/i18n/core.ts`): language
  list, browser-language matching, `{placeholder}` interpolation, plural
  forms via `Intl.PluralRules`, English fallback, `lang`/`dir` on `<html>`.
- All texts of the desktop app and the phone remote move into typed message
  files, one per language (`src/shared/i18n/locales/`).
- A language picker in the desktop header, the phone remote and the website
  navigation; the choice is remembered per device.
- The website translates its interface texts and the texts of
  `site/content.json` (`site/i18n/<lang>.json`); `?lang=xx` links to a
  language, `hreflang` links point search engines to each version.
- Arabic is laid out right to left (logical CSS properties).
- `scripts/site/i18n.mjs` (part of `scripts/check.sh`) and a unit test fail
  when a language misses a text or a placeholder.
- New "Speaks your language" feature card on the website and in the README.

## Capabilities

### New Capabilities

- `i18n`: languages, language choice, translated texts, right-to-left layout.

### Modified Capabilities

None.

## Impact

No new dependencies. Every new UI text needs an entry in all seven message
files (the type checker enforces it for the apps, `scripts/site/i18n.mjs`
for the website). Screenshots and the tour video stay English. Error texts
that come from the Rust engine are not translated yet.
