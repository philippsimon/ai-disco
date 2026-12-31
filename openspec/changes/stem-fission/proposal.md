# Proposal: Stem Fission as a stem model for computers with a GPU

## Why

The owner wants Meta's Stem Fission next to SCNet, SCNet-large and HT-Demucs
(2026-12-30, #319), and only where a suitable GPU runs it: on a CPU a song
takes about 22 minutes (ADR-0012, amendment).

## What Changes

- A fourth model, Stem Fission `v1-Small`, in Settings > Sound.
- It can be picked only when a suitable GPU is found; otherwise its card is
  greyed out and says why.
- The stem worker can run a model on the GPU through ONNX Runtime's WebGPU
  plugin, downloaded on first use like the runtime.

- SCNet, SCNet-large and HT-Demucs run on the graphics card too where there
  is one with 2 GB or more; an option turns that off, and a failing card
  falls back to the CPU.
- A benchmark compares the models on CPU and GPU with a song the user picks.

## Impact

- Engine: `stems/{dsp,models,runtime,worker,mod}.rs`.
- UI: `StemSettingsPanel.vue`, `LibraryView.vue`, locales, demo fixtures.
