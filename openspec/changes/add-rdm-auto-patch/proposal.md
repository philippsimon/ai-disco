# Proposal: RDM discovery and auto-patch

## Why

Setting up the rig (addresses, modes) is the most technical step for hobby
users; a lighting tech finds the fixtures by RDM and patches them in one go
(issue #113). The channel test console (`add-channel-test`) covers the test
mode; discovery and auto-patch were left for the owner's decision, who chose
to build them for v0.4.0 (2026-12-19).

## What Changes

- RDM (ANSI E1.20) in the engine: discovery by binary search with mute and
  un-mute, DEVICE_INFO, labels, personalities, IDENTIFY_DEVICE and
  DMX_START_ADDRESS.
- Interfaces: ENTTEC DMX USB Pro (labels 7, 11, 12 and received data) and
  Art-Net nodes (ArtTodRequest/ArtTodData, ArtRdm on UDP 6454). sACN, Open
  DMX and "off" report that they cannot do RDM.
- RDM jobs run in the DMX output loop between frames, so the interface is
  never used by two threads; the show pauses while a search runs.
- Auto-patch: each found device gets a fixture type (same RDM model id and
  personality from an imported Open Fixture Library type, else a type whose
  name contains the model name with the same channel count, else a new
  generic type with the device's channel count). Devices whose addresses
  clash are moved to the first free gap of their universe by RDM; fixtures
  already patched at a device's address with its channel count are kept.
- Fixture types keep the RDM model of Open Fixture Library imports
  (`rdm.modelId`, `rdmPersonalityIndex`).
- Desktop: "Find fixtures (RDM)" in the light settings: search, list with
  type and address (or move), flash button, "Patch found fixtures".

## Capabilities

### New Capabilities
- `rdm-auto-patch`: find fixtures by RDM and patch them automatically.

## Impact

- New `lights/rdm.rs`; `lights/dmx.rs` (RDM ports), `Profile.rdm`,
  `ofl.rs`, `lightshow.rs` (job queue), `Engine::rdm_apply`; Tauri
  `lights_rdm_status`, `lights_rdm_scan`, `lights_rdm_identify`,
  `lights_rdm_apply`; desktop `RdmPanel.vue`; texts in every locale; website
  feature `rdm`.
