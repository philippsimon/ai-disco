# Proposal: Channel test console

## Why

Setting up the rig (addresses, modes, what a channel does) is the most
technical step for hobby users; a lighting tech uses a test console for it
(issue #113, partly). The rig test (identify) already flashes one fixture;
stepping through a fixture's channels is missing.

## What Changes

- The light show can send one DMX value to one channel of a fixture for a
  few seconds, on top of the frame, while the fixture is lit like in the rig
  test. Ends by itself or by the DJ.
- Desktop: "Channel test" in the light settings: pick a fixture, a slider
  per channel with its function and the named range at the value (e.g. the
  laser figure), end button, laser safety note.

Not in this change (open owner decision on #113): RDM discovery and
auto-patch.

## Capabilities

### New Capabilities
- `channel-test`: step through a fixture's channels from the app.

## Impact

- `lightshow.rs` (`test_channel`, applied in the output loop), Tauri
  `lights_test_channel`; desktop `ChannelTest.vue`; texts in every locale.
