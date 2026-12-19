# Design: RDM discovery and auto-patch

## Ports

`RdmPort` has two calls: `discover() -> [(universe, UID)]` and
`transact(universe, request) -> response`. A `Controller` numbers
transactions and checks replies (source, PID, command class, ACK/NACK).

- ENTTEC DMX USB Pro: the app runs the discovery itself (`discover_all`
  over the `RdmBus` steps unique branch, mute, un-mute). Requests go out
  with label 7 (label 11 for DISC_UNIQUE_BRANCH); answers arrive as label 5
  (status byte, then the bytes from the line) or label 12 (no answer).
- Art-Net: the node discovers. The app asks for the table of devices
  (ArtTodRequest, TodFull) of every universe it sends, collects ArtTodData
  for 3 s, and sends requests as ArtRdm (RDM without start code). It needs
  UDP port 6454 for answers; if another program holds it, the error says so.

## Threading

`LightShow` keeps an `RdmState` and a job queue. The 40 Hz output loop runs
one job after sending a frame (`run_rdm`), on the sink it owns. The UI polls
`lights_rdm_status` while `busy`.

## Auto-patch

`rdm::plan(devices, patch, profiles)`:
1. Patched fixtures that are not found devices keep their channels.
2. Devices in address order: keep the address if it is free, else take the
   first free gap of the universe (0 = none).
3. A fixture already patched at the device's address with its channel count
   counts as this device (`existing`), the DJ's type wins.
4. Type: RDM model (and personality) → name contains model → generic.

`Engine::rdm_apply` queues `SetAddresses` for moved devices, adds new
fixtures (unique names from the device label or model) and generic types to
the DJ's own types, and saves the light config.

## Testing

`SimulatedLine` answers like real fixtures (also through the wire format)
and backs the unit tests and the website demo.
