# Proposal: Library of proven light looks

## Why

The AI invents light scenes per song from scratch. Lighting technicians and
mobile DJs reuse a vocabulary of proven looks that work on typical small and
medium rigs (issue #119).

## What Changes

- A curated library of 23 looks (`lights/looks.rs`), each a movement (ballyhoo,
  fan, crossing beams, circles, floor sweep, ceiling bounce, beams up, drift,
  tilt rise), a colour effect (song colours, chase, rainbow wave, two colours,
  warm uplight, cool blue + UV, sunset, white hit) and an intensity pattern
  (kick pulse, build-up with strobe burst, blackout before the drop,
  breathing, slow fade, steady), with a description, energy, moment flag and
  safety note. Moments: reception, first dance, entrance, party peak, last
  song, speech.
- Looks adapt to the rig and groups: they run per slot (groups stay in sync),
  lamps without pan/tilt ignore the movement, colours start from the song
  palette, strobe only when allowed.
- The DJ can trigger a look (`ShowSettings.look`); it overrides the automatic
  show until set back to automatic.
- AI light plans get the library in the stable prompt part and may pick a look
  per section (`SectionPlan.look`, kept in song YAML files); the live show and
  the scene preview play it.
- Desktop: look picker in the show settings, names in every locale. Website
  feature `looks`.

## Capabilities

### New Capabilities
- `look-library`: proven looks the DJ and the AI can use.

## Impact

`lights/looks.rs` (new), `show.rs`, `figures.rs`, `lightplan.rs`, `songdb.rs`,
`scenes.rs`, `lightshow.rs`; `LookPicker.vue`. Presets (#65) can reference
looks once they land.
