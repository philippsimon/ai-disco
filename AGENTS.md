# Agent guide

Instructions for AI coding agents (Claude Code, Codex, Cursor, ...) and humans
working on this repository. Keep this file short and current.

## What this is

An AI DJ desktop app for Windows, macOS and Linux. It builds a playlist for an
occasion with AI, plays and mixes the songs, and drives a DMX light show that
follows rhythm, song structure and lyrics. A phone remote (web page served by
the app on the local network) shows the playlist and can fade or switch to
another song. Music source: local files first, Amazon Music where its API
allows.

## Read first

1. `docs/adr/README.md` – decisions and their status. `Proposed` ADRs are
   waiting for the owner: do not silently change them.
2. `openspec/specs/` – current behaviour (source of truth for *what*).
3. `openspec/changes/` – planned/in-progress work.
4. `docs/scrum.md` – roles, board, priorities, dependencies, Definition of
   Done (ADR-0002). Pick work with `scripts/ticket.sh next`.
5. `docs/workflow.md` – branch + worktree workflow.

## Commands

| Command | Purpose |
| --- | --- |
| `scripts/check.sh` | Everything that gates a merge (extended once the stack is chosen) |
| `openspec list` / `openspec validate --all` | Inspect / validate specs |
| `scripts/ticket.sh next\|board\|move\|block` | Backlog and board status (labels) |
| `scripts/worktree.sh new\|pr <id> [issue]` | Worktree per ticket, open its PR |

## Workflow rules

- Spec first: every feature starts as an OpenSpec change
  (`openspec new change <id>`: proposal, specs, design, tasks).
- One change = one branch `feature/<id>` = one worktree
  (`scripts/worktree.sh new <id>`).
- Every change has a ticket (GitHub issue) and lands through a PR that
  closes it (`scripts/worktree.sh pr <id> <issue>`). Never push to `main`.
- A PR merges automatically (squash) when CI is green and a reviewer agent
  that did not write it approved. Max. 4 tickets in progress at once.
- PR titles and commits use Conventional Commits (`feat:`, `fix:`, ...);
  versions and the changelog are derived from them (ADR-0003).
- Need a decision that changes the product or stack? Write a `Proposed` ADR
  and ask the owner; keep working on the recommended option if it is easy to
  undo.
- Small commits, imperative messages, no unrelated reformatting.

## Code rules

- Docs and code comments are English.
- Timing-critical work (audio mixing, DMX output loop) never runs on the UI
  thread.
- Track analysis results (beats, sections, lyrics timing) are cached per track
  and reproducible: same input file, same result.
- Never commit copyrighted audio, lyrics or artwork. Tests use generated or
  royalty-free audio.
- Secrets (API keys, Amazon tokens) come from the OS keychain or environment,
  never from the repository.
- New dependencies need a licence compatible with MIT distribution (watch out
  for AGPL/GPL audio libraries) and a reason in the PR.
