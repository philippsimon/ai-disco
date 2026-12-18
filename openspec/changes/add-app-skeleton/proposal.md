# Proposal: App skeleton

## Why

ADR-0004 chose Tauri 2 with a Rust engine and a Vue 3 UI. Every feature needs
the same base: a desktop app that starts on Windows, macOS and Linux, an
engine crate that can be tested without a window, and CI that proves all
three platforms build.

## What Changes

- Cargo workspace with `crates/engine` (no UI) and `src-tauri` (Tauri shell).
- Vue 3 + TypeScript + Vite UI with two entry points: desktop window
  (`index.html`) and phone remote (`remote.html`).
- `scripts/check.sh` runs OpenSpec validation, type check, unit tests, build,
  `cargo fmt`, `clippy` and `cargo test`.
- CI runs the check on Linux and builds/tests on Windows and macOS; the
  release workflow attaches installers for all three.

## Capabilities

### New Capabilities

- `app-platform`: supported operating systems, engine/UI split, quality gate.

### Modified Capabilities

None.

## Impact

New dependencies: `tauri` 2, `vue` 3, `vite`, `vitest`. Linux builds need
WebKitGTK 4.1, ALSA and udev development packages.
