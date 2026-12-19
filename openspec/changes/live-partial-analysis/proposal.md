# Proposal: use partial analysis results live (#229)

## Why

The deck waveform of a song being analysed grew piece by piece (#180), but
its beats only appeared once the whole song was decoded and analysed, and a
YouTube song showed nothing until its capture was complete. The light show
waited for the full analysis too; meanwhile only the live beat detector,
which needs a few seconds to lock on, drove the lights.

## What changes

- `analysis::analyze_partial`: tempo, beats, downbeats, energy and sections
  of the first part of a song; beats in the last 1.5 s are left out.
- The background analysis analyses the decoded part of an urgent song (on
  the decks, next, on the headphones) on a helper thread: first after 10 s
  of audio, then every 15 s more, one partial analysis at a time. YouTube
  captures do the same for their gap-free part around the newest block and
  also publish its waveform.
- `LightShow::offer_partial/partial`: the partial analysis drives the
  lights of an unanalysed song while the play position lies inside the
  analysed part (at least 2 s before its end). The live beat detector keeps
  listening and takes over past that point. The full analysis replaces it.
- `WaveView.analysed`: the deck display shows partial beats and keeps
  fetching until the beats of the whole song are there; a partial waveform
  is fetched whole once it is complete.

## Impact

`analysis.rs`, `analyzer.rs`, `lightshow.rs`, `youtube.rs`,
`src/desktop/wave.ts`, `WaveDecks.vue`, `LibraryPreview.vue`.
