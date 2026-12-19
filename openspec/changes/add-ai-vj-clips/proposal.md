# Proposal: AI VJ clip mix from a loops folder

## Why

Without a music video the screens show generated visuals. A VJ mixes loops
and clips that fit the song's mood and cuts them on the beat (#115).

## What Changes

- Video settings get a loops folder and a "Mix loops on the beat" switch.
- Screens report tags for each loop they play, read from three frames:
  main colours, brightness and motion.
- Per song section the engine picks up to four loops (untagged ones first,
  then the best fits for the song palette and energy, ties shuffled per
  section) and how many beats lie between cuts (chorus 4, verse 8, intro,
  break and outro 16). Screens cut on the beat grid, keep the loop time in
  step with the song and tint the loop with the song palette; event images,
  overlays and beat flashes stay on top.
- `GET /media/loop/{id}?key=…` serves a loop; Tauri `video_loops` lists them.
- No clips are committed; the settings text asks for loops the DJ may show
  (royalty-free or CC0 packs).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `video-output`: AI VJ clip mix.

## Impact

New engine module `vj`, show frame, server route, screen page, Video
settings, texts in all locales, website text. No new dependencies. Tags
live in memory: screens re-tag after a restart.
