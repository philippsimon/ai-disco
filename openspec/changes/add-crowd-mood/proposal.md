# Proposal: Crowd mood from a webcam

## Why

A good DJ watches the dance floor. With a webcam the app can see whether
people dance and adapt the lights and the next songs.

## What Changes

- Optional webcam use, off by default. The desktop window measures
  movement in small grayscale frames twice a second and sends only two
  numbers (movement intensity, share of the picture that moves) to the
  engine. No picture is stored or sent anywhere. A red dot in the header
  shows while the camera is on; the camera stops when the feature is off.
- The engine smooths the numbers (20 s) into an energy 0..1 and a level:
  calm, warming up, dancing, wild (with hysteresis).
- Lights: optionally softer (70 %) for a calm room, full when people dance.
- Playlist: "Adapt next songs now" asks the chosen AI (ADR-0005) for 3 to 5 songs that fit
  the crowd and the occasion; optionally this happens by itself when the
  level changed and held for 90 s (at most every 5 minutes). The songs go
  after the next song and after scheduled guest wishes. Guest wish judging
  also sees the mood.

## Capabilities

### New Capabilities

- `crowd-mood`: webcam mood estimate and its effects.

### Modified Capabilities

None.

## Impact

No new dependencies (browser camera API in the desktop window; Tauri
shell uses `tokio` time for the steering loop, already in the tree). macOS
needs `NSCameraUsageDescription` (added in `src-tauri/Info.plist`).
