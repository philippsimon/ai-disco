# Proposal: Guest voting and reactions

## Why

Guests can wish songs but cannot show what they like. The DJ has little
feedback besides the webcam (#95).

## What Changes

- Guest page: a 👍 vote button on every upcoming song (one vote per phone
  and song, at most 5 open votes) and reactions to the playing song: 🔥
  fire, ❤️ love, 🔊 too loud (one reaction per phone every 8 s).
- A song that reaches N votes (default 3, 0 = never) moves up once: after
  the next song and after scheduled wishes, never further down.
- Three fire or love reactions within 15 s flash the lights (at most every
  20 s, can be switched off).
- The DJ sees reaction counts (including "too loud") and the most voted
  songs above the wishes; settings in Settings › Guests.

## Capabilities

### New Capabilities

- `guest-votes`: votes, reactions, promotion, light flashes.

### Modified Capabilities

None.

## Impact

Engine module `votes.rs`, `Settings.votes`, guest API
`GET/POST /api/guest/votes`, `POST /api/guest/react`, Tauri commands
`votes_*`, guest page, desktop `GuestFeedback` and guest settings, texts in
all locales, website feature `votes`. No new dependencies.
