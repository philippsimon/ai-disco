# Proposal: AI playlist without an occasion

## Why

The owner wants a playlist even when there is no particular occasion: the AI
should then simply make a good playlist from the songs in the library (#77).

## What Changes

- The occasion field in the AI panel is optional; "Plan playlist" works with
  it empty.
- Without an occasion the prompt asks for the best, well-shaped party
  playlist the library allows (warm-up, peaks, breathers, ending).
- `PlaylistRequest.occasion` defaults to empty.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ai-playlist`: the occasion becomes optional.

## Impact

Engine prompt, AI panel, UI texts in all locales, website text. No new
dependencies.
