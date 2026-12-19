# Proposal: a song can be in the playlist more than once (#228)

## Why

A DJ sometimes wants a song twice in one evening (the party anthem at the
start and again at the end). The library blocked this: a song that was
already in the playlist had a disabled + button and could not be dragged.

## What changes

- Library songs that are already in the playlist stay greyed out, but their
  + button, dragging them into the playlist and the pre-listen player's
  "+ Playlist" button add them again ("Add again").
- "Add all" still skips songs that are already in the playlist, and AI
  suggestions still do not add a song twice.
- The desktop playlist and the phone remote list repeated songs as separate
  rows (keys per entry, not per song).
- When the playlist changes while a repeated song plays, the engine keeps the
  playing entry (the copy nearest to where it was), not the first copy.
