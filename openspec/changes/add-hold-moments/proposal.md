# Proposal: Moments that wait

## Why

Entrances, speeches, cake cutting or the first dance rarely last exactly
one song. A DJ loops or extends the music and switches on cue (issue
#108).

## What Changes

- Per playlist song, *hold* options: loop a part until "continue", start
  at the first chorus, play for a number of minutes.
- The loop is musical: the strongest chorus that ends before the mix-out
  point, in whole 4-bar groups, else the last 8 bars; without a beat grid
  the last 16 s. While it loops the automix waits.
- *Continue* (desktop transport bar or phone remote) ends the loop and
  mixes into the next song from the next downbeat.

## Capabilities

### Modified Capabilities

- `playback`: held moments.

## Impact

`player.rs` (`Hold`, `loop_range`, loop in `tick`, `continue_hold`),
`mixer.rs` (deck loop), `engine.rs`, `remote/server.rs`
(`/api/continue`); Tauri commands `player_set_hold`, `player_continue`;
`PlaylistPanel.vue`, `TransportBar.vue`, remote `App.vue`; locales;
website text of *mc*.
