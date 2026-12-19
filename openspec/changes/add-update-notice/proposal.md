# Proposal: Update notice

## Why

Users learn about new versions only by visiting GitHub Releases (#101).
Signed installers and in-app installation need certificates and an owner
decision (ADR-0011); a notice works without any secret.

## What Changes

- The engine asks the GitHub Releases API at start and once a day, picks the
  newest release of the chosen channel (stable, or also `-test` builds) and
  reports it when it is newer than the running version.
- The desktop shows a dismissible notice with a *Download* button that opens
  the release page in the browser (only this project's release pages).
- Settings › General: switch the check off, include test builds.

## Capabilities

### New Capabilities

- `update-notice`

## Impact

- Engine `updates.rs`, `Settings.updates`. Tauri: `updates_*` commands,
  plugin `tauri-plugin-opener` (MIT/Apache-2.0, official) to open the page.
- ADR-0011 (Proposed) for signing and the Tauri updater.
