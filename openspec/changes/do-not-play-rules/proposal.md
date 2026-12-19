# Proposal: Do-not-play list and content filters

## Why

Hosts often say "no Schlager" or "this is a kids' party". The AI and guest
wishes do not know such rules (#88).

## What Changes

- Per event: blocked songs ("Artist - Title" or title), blocked artists,
  blocked genres and a "no explicit lyrics" filter, edited in Settings ›
  Guests.
- The AI planner and mood steering only see allowed songs and get the rules
  in their prompt; wish judging gets the rules too.
- A guest wish whose songs are all blocked gets the new status `blocked`:
  guests see a friendly localized answer, the DJ sees which rule matched and
  can still play it.

## Capabilities

### New Capabilities

- `content-rules`: do-not-play list and content filters.

### Modified Capabilities

None.

## Impact

Engine module `rules.rs`, `Settings.rules`, `PlaylistRequest.rules`
(engine-set), wish status `blocked`, Tauri commands `rules_get`/`rules_set`,
desktop `RulesPanel`, guest page status, texts in all locales, website
feature `rules`. No new dependencies.
