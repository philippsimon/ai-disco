# Proposal: Fixture groups with their own synced effects

## Why

A DJ with several pars and moving heads wants lamps to act as groups: all
lamps of a group in sync, while other groups do something else, such as
moving heads turning together or mirrored and one group in bluish colours
against a reddish one, without losing the song's colours (issue #60).

## What Changes

- The light settings get a list of groups (name, motion, colours); each
  fixture can name its group.
- The show generator gives each group one shared timing: its members chase,
  alternate, sweep and pulse together; groups take turns and alternate
  against each other.
- Motion `auto` (default: by the mood of the song, together in calm parts,
  mirrored in choruses and energetic verses), `together` or `opposite` (every
  second moving head mirrors its pan).
- Colours relative to the song colours: `song`, `neighbour` (close, not the
  same), `contrast` (opposite hue), `warm` (pulled towards red), `cool`
  (pulled towards blue). They follow the song's sections, so colours keep
  changing and still fit together.
- A group can belong to another group (`linkedTo`, `link` same or mirrored):
  it plays in sync with that group, with its motion and colours; mirrored
  heads turn the other way, so the same lamps left and right of the stage
  move symmetrically. Loops are ignored.
- Lasers of a group with the same fixture type show the same automatic figure.
- The AI planner's rig description names each fixture's group. Groups are
  left out of the rig hash, so regrouping does not invalidate approved scenes.
- Desktop: a group column in the fixture list and a groups editor (add,
  rename, remove, motion, colours), in every locale; website feature `groups`.

## Capabilities

### New Capabilities
- `fixture-groups`: groups of fixtures that play together.

## Impact

Engine (`lights/groups.rs`, `show.rs`, `figures.rs`, `lightplan.rs`), desktop
light panel, demo fixtures and website. Settings stay backwards compatible
(missing groups = no groups).
