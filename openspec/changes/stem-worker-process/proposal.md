# Proposal: Stem separation in its own low-priority process

## Why

The owner noticed that separating songs into stems (#244) slows down the
whole app (2026-12-20, #271). ONNX Runtime used all cores but two inside
the app process, next to audio, waveforms and the UI.

## What Changes

- The app starts itself again with `--stem-worker` for every song to
  separate; the child loads ONNX Runtime and the model, runs the
  separation and hands the sources back through files in the stem models
  folder. Progress comes over its stdout.
- The child runs at the lowest CPU priority (nice 19 on Linux and macOS,
  idle priority class on Windows), so it only gets cores nothing else needs.
- Turning stems off or picking another model kills the child at once.
- A crash of ONNX Runtime only ends the child; the song is marked as failed.

## Impact

- Engine: `stems/worker.rs` (new), `stems/mod.rs`; `libc` on Unix.
- Tauri: `main.rs` hands `--stem-worker` to the engine before the app starts.
