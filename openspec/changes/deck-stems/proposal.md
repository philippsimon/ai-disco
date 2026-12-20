# Proposal: Stems per deck

## Why

The owner wants to mute vocals, melody, bass and drums per deck like on
current DJ software (issue #244). ADR-0012 (accepted 2026-12-20) chose
SCNet by default, SCNet-large and HT-Demucs selectable, separated in the
background ahead of play, models downloaded on demand.

## What Changes

- The engine separates the playlist's songs in the background (decks and
  the next song first) into vocals, drums, bass and melody with the chosen
  model, through ONNX Runtime. ONNX Runtime 1.31 and the model are
  downloaded on first use (checked by SHA-256 where pinned) into the app's
  data folder; nothing ships in the installer. Intel Macs have no ONNX
  Runtime build: stems are not available there.
- Stems are cached per song content hash and model as Opus (vocals, drums,
  bass; melody is the mix less the three), with a size limit.
- A deck that has its song's stems mutes and unmutes each stem; the gains
  glide over ~10 ms. With every stem on, the deck plays the mix unchanged.
- Settings > Sound: model cards (SCNet, SCNet-large, Demucs) with quality
  per stem, size and download state, the separation progress and the cache
  limit (draft C, owner 2026-12-20).
- Deck stem buttons (vocals, instruments group, melody, bass, drums) and
  stem-coloured waveforms (layout A14, shown as a picture first). The
  top-bar "Vocals off" button goes away in the same change (owner
  2026-12-20).

## Impact

- Engine: new `stems/` (`dsp.rs`, `models.rs`, `runtime.rs`, `store.rs`,
  worker in `mod.rs`), `mixer.rs` (stems per deck, `DeckControl.stems`),
  `analyzer.rs` (`DeckWave.stems`), settings `stems`.
- Dependencies: `ort` 2.0.0-rc.15 (`load-dynamic`, pinned), `opus`
  (libopus, BSD), `flate2`, `tar`, `zip` (unpack ONNX Runtime).
- Desktop: deck stem buttons, coloured waves, stem settings.
- Not tested with the real models in the agent sandbox (Hugging Face is
  not reachable there): the pipeline is tested with a fake model through
  the real ONNX Runtime.
