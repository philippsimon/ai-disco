# Proposal: AI playlist for an occasion

## Why

The first goal of the app: describe the occasion and get a fitting playlist
from your own music.

## What Changes

- The DJ describes the occasion in free text and the wanted length; Claude
  (Opus 5.5) plans a playlist in play order from a numbered catalogue of the
  library (artist, title, genre, year, length, BPM when analysed).
- Structured output: title, summary and songs with a short reason each;
  unknown or duplicate catalogue numbers are dropped.
- The DJ reviews the plan and replaces or extends the playlist; replacing
  keeps the playing song so music does not stop.
- The Claude API key is stored in the OS keychain (or read from
  `ANTHROPIC_API_KEY`).

## Capabilities

### New Capabilities

- `ai-playlist`: planning playlists with Claude.

### Modified Capabilities

None.

## Impact

New Rust dependencies: `anthropic` (official SDK, Apache-2.0), `schemars`
(MIT), `keyring` (MIT/Apache-2.0). Sends the library's song metadata (not
audio) to the Claude API.
