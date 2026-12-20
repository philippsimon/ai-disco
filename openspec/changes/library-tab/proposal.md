# Proposal: Library tab with folders and stem models

## Why

The owner wants a library view of its own (2026-12-20, #291): a top tab
after Music that takes the whole window and lists every song with its
folder or source and the stem model it was split with, so the DJ can add
songs as the next one or at the end of the playlist.

## What Changes

- New top tab "Library" (line icon) between Music and Lights.
- Left: folder tree from the music folders in the settings (main folder and
  extra folders) with their sub-folders, and YouTube as a source. A folder
  shows its songs and those of all its sub-folders; counts include them.
- Right: table with title, artist, folder / source, length, BPM (when
  analysed) and stem model (model name, "splitting … n %", "waits for
  <model>", "not split yet", "not possible" for YouTube). Search, a stems
  filter (all / with / without) and "Stems: x of y split". Sortable columns.
- Per row: headphone button to pre-listen (the #203 player docks under the
  list; Space and arrow keys as in the library panel), "Play next" and
  "Add to the end of the playlist". A short note confirms the add.
- Right-click menu: play next, add to the end, and "Split stems again with"
  SCNet / SCNet-large / HT-Demucs (check mark on the current model). The new
  stems replace the song's old ones.
- Engine: `library_songs` (stem model, separation progress, queued model and
  cached BPM per library song; reads caches only) and `stems_request`
  (queue a song for another model; the worker takes these first).

## Impact

- Engine: `libview.rs`, `stems/mod.rs`, `stems/store.rs`, `lightshow.rs`
  (`cached_bpm`). Shell: two commands. Desktop: `LibraryView.vue`,
  `libraryTree.ts`, `App.vue`, `ViewIcon.vue`, texts in every locale.
