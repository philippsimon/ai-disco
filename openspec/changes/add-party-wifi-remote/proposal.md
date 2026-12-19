# Proposal: Phone pages that survive party Wi-Fi

## Why

On a party Wi-Fi phones drop out. The DJ remote and the guest page then
have to be reopened, and guests need the right address to find the guest
page at all.

## What Changes

- The DJ remote reconnects with back-off and at once when the phone is
  online or visible again, resyncs state and wishes, and shows the last
  known playlist with a "reconnecting" note meanwhile.
- The guest page backs off while offline, keeps showing the last queue and
  refreshes as soon as the network is back.
- A service worker caches the page shell where browsers allow it (https,
  localhost); the guest page gets its own web manifest.
- Video screens can show a big QR code for the guest page (setting in the
  video section).
- The engine announces itself as `ai-disco.local` via mDNS; the remote
  settings show that address next to the IP address.

## Capabilities

### New Capabilities

- `phone-remote-resilience`: reconnecting phone pages, guest QR on screens,
  mDNS name.

## Impact

- `src/shared/reconnect.ts`, `src/remote/*`, `src/guest/*`, `src/video/App.vue`,
  `public/sw.js`, `public/guest.webmanifest`.
- Engine: `remote/mod.rs` (mDNS), route `/api/show/guest`, `VideoSettings.guest_qr`.
- New dependency `mdns-sd` (MIT OR Apache-2.0), pure Rust mDNS responder.
