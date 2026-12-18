# AI Disco

An AI DJ for parties and events:

- **Playlist for an occasion**: describe the event ("40th birthday, 80s and
  90s, slow songs at the end") and the AI builds the playlist.
- **Mixing**: crossfades and beat-matched transitions between songs.
- **Light show**: a DMX light show generated from each song's rhythm,
  structure and lyrics.
- **Runs on Windows, macOS and Linux**, with a **phone remote** (web page on
  the local network) to see the playlist and fade or switch to another song.

Status: project setup. Stack: Tauri 2 (Rust core) + Vue 3 / TypeScript
([ADR-0004](docs/adr/0004-technology-stack.md)).

## For contributors and agents

Start with [AGENTS.md](AGENTS.md), the [ADR index](docs/adr/README.md),
[docs/workflow.md](docs/workflow.md) and [docs/scrum.md](docs/scrum.md).

Prerequisites: Node 22, Rust (stable) and the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for
your OS (on Linux also `libasound2-dev` and `libudev-dev`).

```
npm ci
npm run tauri dev    # desktop app with hot reload
scripts/check.sh     # everything that gates a merge
```

## License

MIT. Music, lyrics and artwork are never part of this repository.
