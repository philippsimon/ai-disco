# Proposal: Decks as full DJ players

## Why

The two deck lanes (A/B, ab-decks) only show what the automix does. The
owner wants to play them like real DJ players (issue #240): change tempo
and gain per deck, sync one deck to the other, pre-listen to a deck on the
headphones and start the other deck before it is mixed in.

## What Changes

- Every deck gets a **tempo** control in percent. The range is ±8 % by
  default and can be changed in Settings > Sound. The deck shows the
  adjusted BPM.
- Every deck gets a **gain** (trim) control in dB (−12 … +12) on top of the
  loudness normalisation.
- **Sync** matches a deck's tempo and beat phase to the other running deck
  and keeps it locked until the DJ moves its tempo or presses sync again.
- **CUE** plays a deck on the headphone output (Settings > Sound), in time
  with the deck; for a deck that does not run yet it pre-listens from its
  start point like the library pre-listen.
- The next song can be **started early** on the idle deck: it runs silent on
  the master (audible on the headphones) until it is mixed in. Mixing in
  (button or automix) continues from where it is instead of starting over;
  it can be paused again before.
- YouTube decks get gain and early start, but no tempo, sync or CUE (the
  video player cannot follow them exactly; its audio does not reach the
  headphone output).

## Capabilities

### New Capabilities
- `dj-decks`: manual deck controls (tempo, gain, sync, CUE, early start).

## Impact

Engine (`mixer.rs` deck tempo/trim/bend/early start, `decks.rs` new,
`player.rs` fades into a running deck and matches the outgoing tempo,
`cue.rs` follow mode, `analyzer.rs` deck lane state, settings), Tauri
commands, desktop deck UI (layout chosen by the owner from drafts), locales,
website sources.
