# Design: Library upkeep

- **Polling instead of file-system events.** A cheap fingerprint (paths and
  modification times) every 15 s works the same on Windows, macOS, Linux
  and network drives, without a new dependency. Unchanged files keep their
  parsed tags, so a rescan after one new file reads one file.
- **View = scanned files + found metadata + duplicate filter.** The scanned
  files are kept apart from the view, so toggling duplicates or finding new
  metadata rebuilds the view without touching the disk. `version` grows with
  every rebuild; the shell emits `library-changed` and the desktop reloads.
- **MusicBrainz** recording search with a score of at least 90; year from
  `first-release-date`, genre from the most-voted tag. Misses are stored too,
  so each song is asked once. Network errors stop the run; the next change
  or settings save starts it again. The User-Agent names the app and its
  repository as MusicBrainz asks.
- **Duplicates** compare a normalised artist and title (letters and digits,
  without "(Remastered)" suffixes) and the length. Ties are broken by path,
  so the result is reproducible.
