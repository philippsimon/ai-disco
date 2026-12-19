# Proposal: First-run setup and demo mode

## Why

A new user has to find the music folder, AI provider and key, remote
password and DMX settings in the settings menu, and cannot try the light
show or karaoke without own music and hardware.

## What Changes

- A short setup on first start: music folder → AI provider → phone remote
  (QR code and password) → optional lights. Each step reuses the settings
  panel it belongs to; it can be skipped and run again from Settings ›
  General.
- A demo mode: four generated, royalty-free songs (synthesised in the
  engine, with made-up synced lyrics) are written to the app data folder,
  added to the library and the playlist, and a virtual rig of six fixtures
  is patched when no fixtures exist. DMX output is not changed.

## Capabilities

### New Capabilities

- `first-run`: setup guide and demo mode.

## Impact

- Engine: `demo.rs` (song synthesis, LRC, rig), `Engine::start_demo`.
- Tauri: `demo_start`. Desktop: `SetupWizard.vue`, General settings button.
- Screenshot capture marks the setup as done except in `firstRun` scenes.
