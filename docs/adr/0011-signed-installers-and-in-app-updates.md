# 0011. Signed installers and in-app updates

- Status: Accepted (B now for Windows and Linux; C later, #201)
- Date: 2026-12-19
- Deciders: Philipp (owner)

## Context

Issue #101: users download every release by hand, and unsigned installers
trigger Windows SmartScreen and macOS Gatekeeper warnings ("unidentified
developer", app "damaged" after download on macOS unless the user removes
the quarantine flag). Since 0.3.0 the app shows a notice when a newer
release is out (#153), with a link to the release page; nothing installs by
itself.

Two independent pieces need the owner:

1. **Code signing** (removes OS warnings):
   - macOS: Apple Developer Program (99 USD/year), a Developer ID
     Application certificate, and notarisation with an app-specific password
     or API key in CI secrets.
   - Windows: an OV/EV code-signing certificate from a CA (roughly 200-500
     USD/year, now issued on hardware tokens or cloud HSMs), or Azure Trusted
     Signing (monthly fee, needs a verified organisation or individual
     identity). Without it SmartScreen reputation builds up only slowly.
   - Linux AppImage/deb: no signing needed for users.
2. **In-app updates** (Tauri updater plugin): installers and a
   `latest.json` signed with an updater key pair (minisign); the private key
   lives in CI secrets (`TAURI_SIGNING_PRIVATE_KEY`). It works without OS
   code signing, but on macOS an unsigned updated app is quarantined again,
   so it is only smooth together with piece 1.

## Options

### Option A: Notice only (current state)
Free, no secrets. Users still click through OS warnings and install by hand.

### Option B: Updater key only
Free; one secret in CI. One-click updates on Windows and Linux, still OS
warnings; macOS users keep seeing Gatekeeper prompts.

### Option C: Apple Developer ID + Azure Trusted Signing + updater
Best user experience on all platforms. Costs about 99 USD/year plus the
Azure fee, and the owner has to verify identity with Apple and Microsoft and
add the certificates as CI secrets.

### Update channel
Stable by default; testers can opt into `vX.Y.Z-test` pre-releases (already
in the notice). The updater would use the same two channels with one
`latest.json` per channel.

## Decision

Owner, 2026-12-19: **B now, for Windows and Linux only**; macOS and OS code
signing (**C**) later, once the certificates are granted (probably next
year, #201).

- The update notice becomes a small chip in the top bar. On Windows and the
  Linux AppImage the update downloads in the background and is installed
  only after the DJ confirms, so an update never restarts the app during a
  show (#101).
- macOS (and deb/rpm installs) keep the notice with the download link.

## Consequences

- Release workflow gets signing steps guarded by "secret present", so forks
  and PRs keep building unsigned.
- The public key is in `src-tauri/tauri.conf.json`. Owner tasks: store the
  private key and its password as the `TAURI_SIGNING_PRIVATE_KEY` and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets and keep a backup (losing it
  means every user reinstalls once by hand); for C, enrol in the Apple
  Developer Program and a Windows signing service (#201).
- macOS updates come with C: add `--config src-tauri/tauri.updater.conf.json`
  to the macOS build and allow the updater on macOS in `updater.rs`.
