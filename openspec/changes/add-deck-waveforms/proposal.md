# Proposal: deck waveforms with beats and background analysis (#180)

## Why

DJ tools show the audio of both decks above everything else, so the DJ sees
where the beats and the breaks are and how the next song lines up during a
transition. AI Disco only showed a progress bar, and a song was analysed
only once it was loaded for playing (or by the pre-event check).

## What changes

- The music view shows two waveform lanes at the top: the playing (or
  outgoing) song and the incoming or next song. Each lane shows a window of
  a few seconds (4-60, zoomable) around the play position, coloured by bass,
  mids and highs, with beat and downbeat markers from the same beat grid
  that drives the DMX show and the beat-matched transitions.
- Waveforms (100 points per second) and analyses are cached per song under a
  fast hash of the file content (SHA-256 of size and three 256 KiB samples)
  in the app's settings folder (`waveforms/`, `analysis/`).
- A background worker analyses songs without waveform or analysis: songs on
  the decks and the next song first (never interrupted), then the rest of
  the playlist, then the library (can be switched off). A song pulled to the
  top interrupts a less urgent job. While a song is decoded its waveform is
  published piece by piece, so the display fills in live.
- Settings → Sound: window length, library analysis. The waveforms are
  always shown (#207).

## Impact

- Engine: new `waveform.rs` (builder, content hash, cache, settings) and
  `analyzer.rs` (worker, priorities, views); `decode.rs` decodes in chunks
  with cancel; `analysis.rs` cache keyed by content hash (old caches are
  rebuilt once in the background); `settings.rs` (`waves`).
- Tauri commands `wave_decks`, `waveform`, `wave_settings`,
  `wave_set_settings`; desktop `WaveDecks.vue`, `WaveSettingsPanel.vue`,
  `wave.ts`.
