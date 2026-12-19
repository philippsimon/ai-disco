# 0002. Scrum workflow with worktrees, PR gates and GitHub Projects

- Status: Accepted (taken over from the owner's AI project setup, iq-test ADR-0007 and ADR-0011)
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude

## Context

The project is built mostly by AI coding agents, several in parallel. The
owner uses the same workflow in other AI projects: tickets in a
prioritized backlog on GitHub Projects, one worktree per change, and every
change tested and reviewed before it merges automatically.

Agent sessions can use the GitHub REST API, but not GraphQL; GitHub Projects
(v2) is GraphQL-only.

## Decision

The full process is in [docs/scrum.md](../scrum.md) and
[docs/workflow.md](../workflow.md):

- **Tickets** are GitHub issues (story / task / bug templates). Each feature
  ticket maps to one OpenSpec change id.
- **Branches and worktrees**: one change = branch `feature/<change-id>` in
  its own worktree under `../ai-disco-worktrees/<change-id>`.
- **Board columns** are `status:*` labels (Backlog → Ready → In progress →
  In review → Done); the `project-sync` workflow mirrors them to the board.
- **Priorities** (`priority:P0`…`P3`), dependencies via GitHub's "blocked by"
  relation plus a `Blocked by: #n` line.
- **WIP limit**: at most four tickets In progress.
- **Merging** only through a PR (`Closes #n`), squash-merged automatically
  when CI (`scripts/check.sh`) is green and an independent reviewer agent
  approved. `main` is protected.

## Consequences

- Every change has a ticket, a PR, a test run and a review.
- The owner has to do the one-time setup in docs/scrum.md (project board,
  token, branch protection).
