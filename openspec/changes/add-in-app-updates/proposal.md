# Proposal: In-app updates for Windows and Linux

## Why

Since #153 the app only links to the release page (#101). The owner decided
(ADR-0011) to install updates in the app now on Windows and Linux with the
Tauri updater signature; macOS follows once the app is code-signed (#201).
An update must never restart the app during a show by itself.

## What Changes

- The update notice becomes a small chip in the top bar instead of a banner.
- On Windows and the Linux AppImage the update of the version found by the
  check (#153) downloads in the background, verified with the updater key.
- It is installed only when the DJ clicks *Install and restart* in the
  chip's dialog; the dialog warns when music is playing.
- macOS and deb/rpm installs keep the download link.
- Release workflow: with the `TAURI_SIGNING_PRIVATE_KEY` secret, Windows and
  Linux builds create signed update packages and `latest.json` per release.

## Capabilities

### New Capabilities

- `in-app-updates`

## Impact

- Tauri: `tauri-plugin-updater` (MIT/Apache-2.0, official Tauri plugin),
  `src-tauri/src/updater.rs` (`updates_can_install`, `updates_download`,
  `updates_install`), public key in `tauri.conf.json`,
  `tauri.updater.conf.json` for signed builds.
- Desktop `UpdateNotice.vue` (chip + confirmation), locales.
- Workflows: `installers.yml` and its callers pass the signing secrets.
- ADR-0011 Accepted (B now, C later).
