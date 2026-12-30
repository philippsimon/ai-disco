# Proposal: Stem Fission as a stem model for computers with a GPU

## Why

The owner wants Meta's Stem Fission next to SCNet, SCNet-large and HT-Demucs
(2026-12-30, #319), and only where a suitable GPU runs it: on a CPU a song
takes about 45 minutes (ADR-0012, amendment).

## What Changes

- A fourth model, Stem Fission `v1-Small`, in Settings > Sound.
- It can be picked only when a suitable GPU is found; otherwise its card is
  greyed out and says why.
- The stem worker can run a model on the GPU through ONNX Runtime's WebGPU
  plugin, downloaded on first use like the runtime.

## Impact

- Engine: `stems/{dsp,models,runtime,worker,mod}.rs`.
- UI: `StemSettingsPanel.vue`, `LibraryView.vue`, locales, demo fixtures.
- Hosting for the converted ONNX file.
