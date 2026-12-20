# Architecture Decision Records

We record significant decisions as ADRs using the format from
[Michael Nygard](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions).

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-scrum-workflow.md) | Scrum workflow with worktrees, PR gates and GitHub Projects | Accepted, squash merge superseded by 0008 |
| [0003](0003-versioning-and-releases.md) | Versioning and releases (SemVer, release-please) | Accepted, release PR rule superseded by 0006, release-please by 0008 |
| [0004](0004-technology-stack.md) | Technology stack (Tauri 2 + Rust core + Vue 3) | Accepted |
| [0005](0005-ai-providers-for-playlist-planning.md) | AI providers for playlist planning (local, free, subscriptions) | Accepted |
| [0006](0006-release-train.md) | Release train: small releases, shipped when their milestone is done | Accepted, auto-merge superseded by 0007 |
| [0007](0007-test-releases-and-freeze.md) | Test releases, manual final release and release freeze | Accepted |
| [0008](0008-release-branch-without-rewrites.md) | Release branch without rewrites, merge commits instead of squash | Accepted |
| [0009](0009-streaming-sources.md) | Streaming sources besides Amazon Music | Accepted (A local files + find links, D YouTube) |
| [0010](0010-video-output-to-pro-gear.md) | Video output to pro gear (NDI, Spout, Syphon) | Deferred |
| [0011](0011-signed-installers-and-in-app-updates.md) | Signed installers and in-app updates | Accepted (B: in-app updates on Windows/Linux; C later) |
| [0012](0012-stem-separation-for-karaoke.md) | Stem separation (DJ stems and karaoke) | Accepted (C: SCNet default, SCNet-large and HT-Demucs selectable) |

## Process

1. Copy `template.md` to `NNNN-short-title.md` with the next free number.
2. Set status `Proposed` and list the options with consequences.
3. Decisions that change the product goal or tech stack are **asked of the
   project owner** before they become `Accepted`. Work may continue on the
   recommended option while waiting, as long as it is easy to undo.
4. Never edit an accepted ADR's decision; supersede it with a new ADR.
