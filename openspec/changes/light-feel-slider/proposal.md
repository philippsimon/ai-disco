## Why

Philipp (#227) wants every lamp or group to either run in time with the beat or act as ambience that crossfades slowly, like a spot versus a wash. Hue lamps cannot change fast anyway, and washes that flash on every beat look restless.

## What Changes

- A slider per DMX fixture and Hue lamp in the device table, from "in time" (spot) to "ambience" (wash); a slider per group moves all its devices together (draft C, chosen 2026-12-19).
- The show eases every lamp toward its look with a time constant from its feel (0 at once, middle about 0.4 s, ambience about 4 s); ambience lamps never strobe.
- Defaults: DMX in time, streaming Hue lamps soft, slow Hue lamps like a wash (as before).
- The AI light plan reads the feel in the rig description; changing it keeps approved scenes.

## Impact

- Engine: `lights/feel.rs`, `PatchedFixture.feel`, `HueLamp.feel`, lightshow smoothing, lightplan rig text/hash.
- Desktop: DeviceTable, GroupsEditor, shared/lights.ts, locales.
