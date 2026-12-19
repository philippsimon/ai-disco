# Proposal: Sound-to-light for unanalysed songs and line-in

## Why

The show needs a song's analysis (beats, sections). A song that is still
being analysed plays with a dull default show, and music from outside the app
(a band, another DJ, a phone on the mixer) gets no light show at all
(issue #91).

## What Changes

- A live detector (`lights/sound.rs`) finds onsets in the audio, estimates
  the tempo (70-180 BPM) and the loudness and builds a short rolling analysis
  (beat grid, one section whose kind follows the loudness), so the normal show
  generator drives the lights.
- Songs without an analysis follow the detector fed from the mixer's audio
  (on by default, can be switched off).
- "Lights only": when the app plays nothing and an audio input is chosen,
  the input (line-in or microphone, `linein.rs`, cpal) drives the show.
- Status reports the live tempo, whether the show listens, and input errors.
- Desktop: a sound-to-light section in the light settings (switch, input
  picker, live tempo). Website feature `sound`.

## Capabilities

### New Capabilities
- `sound-to-light`: lights from live audio without a prepared analysis.

## Impact

- `crates/engine/src/lights/sound.rs`, `linein.rs` (new), `mixer.rs`
  (`deck_audio`), `lightshow.rs`; `LightConfig.sound`, `LightStatus.listening`/
  `liveBpm`/`lineIn`/`lineInError`; Tauri `lights_audio_inputs`.
- Desktop `SoundPanel.vue`; texts in every locale.
