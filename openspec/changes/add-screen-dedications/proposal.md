# Proposal: Dedications on the screens

## Why

A wish often comes with a dedication ("for Anna, happy birthday!") that
nobody sees (#96).

## What Changes

- Guests can add an optional dedication (up to 80 characters) to a wish.
- The DJ shows or hides it in the desktop wishes panel or on the phone
  remote (`POST /api/wishes/{id}/dedication {show}`); nothing appears
  without approval.
- When a song of the wish starts, screens show the approved dedication with
  the guest's name for 20 seconds, in the song's colours.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `guest-requests`: dedications with DJ approval, shown on the screens.

## Impact

Engine wishes and show frame, remote server, Tauri command, guest page,
wishes panel, phone remote, screen page, texts in all locales, website
text. No new dependencies.
