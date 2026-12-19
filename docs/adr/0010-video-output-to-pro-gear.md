# 0010. Video output to pro gear (NDI, Spout, Syphon)

- Status: Deferred
- Date: 2026-12-19
- Deciders: Philipp (owner)

## Context

Screens are web pages (`video.html`) served by the engine (ADR-0004).
Venues and VJs feed LED walls, projectors and video mixers from tools like
Resolume, MadMapper or OBS, which take NDI (network video) or Spout
(Windows) / Syphon (macOS) (shared GPU textures) as inputs (#117).

Simple corner-pin projection mapping needs no new dependency and ships in
the screen page (`openspec/changes/add-projection-mapping`). Real video
outputs need native code and a licence choice, so they wait for the owner.

## Options

### A. No native output; document capture by OBS
OBS can show a screen URL as a browser source and pass it on (also to NDI
with a plugin). No code, no licence risk; one more program at the party
and the browser source runs a second copy of the screen page.

### B. Spout and Syphon from the Tauri shell
Render the show canvas into a native texture and publish it. Spout and
Syphon are open source under permissive licences (BSD style; to be
verified per version before adding them). Needs per-OS native code and a
way to get the WebView's pixels to the GPU texture (offscreen rendering or
a capture API), which is the hard part. Linux has no equivalent.

### C. NDI
The NDI SDK is proprietary: free to use, but under its own licence
agreement with branding and redistribution terms that must be checked for
an MIT app. Shipping it in the installer may not be allowed; loading an
NDI runtime the user installed (NDI Tools) avoids bundling. Works on all
three OSes over the network.

## Recommendation

Start with A now (a short how-to on the website), then B behind a setting
if VJs ask for it. Decide on C only after reading the current NDI licence
terms together with the owner.

## Decision

Deferred by the owner on 2026-12-19: no NDI, Spout and Syphon output for now. What shipped stays
(see Context); revisit when the owner asks for it.

## Consequences

With A nothing changes in the app. B adds native code per OS and a
rendering path outside the WebView. C adds a proprietary runtime
dependency and its licence obligations.
