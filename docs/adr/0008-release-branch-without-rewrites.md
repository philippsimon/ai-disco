# 0008. Release branch without rewrites, merge commits instead of squash

- Status: Accepted
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude

## Context

release-please rebuilt its release branch on every run and force-pushed it.
The test release `v0.2.0-test` pointed at a commit that was then pushed away
("This commit does not belong to any branch on this repository"). Pull
requests were squashed, so the commits of a branch did not reach `main`.
Philipp decided (2026-12-18): "die branches sollen nicht neu geschrieben
werden. keine commits squashen bitte."

## Decision

- Pull requests merge with a **merge commit**; squash and rebase merges are
  off in the `main` ruleset. Branches are never rewritten (no force-push, no
  rebase); `main` comes into a branch with `git merge`.
- release-please is replaced by `scripts/release/plan.mjs` and `release.yml`:
  - The version and change list come from the first-parent history of `main`
    since the last `vX.Y.Z` tag. A merge commit's body is the PR title, so
    Conventional Commit PR titles still decide the bump (`feat` → minor,
    `fix`/`perf` → patch, breaking → minor before 1.0, major after).
  - The release branch `release/vX.Y.Z` is created from `main` once and then
    only gets new commits: `main` merged in, plus one `chore(release): vX.Y.Z`
    commit with version files and `CHANGELOG.md`. Every test release commit
    stays reachable.
  - `release-final.yml` merges the release PR with a merge commit;
    `release.yml` then tags the version, publishes it and deletes the branch.
- Supersedes the release-please part of ADR-0003 and the squash merge of
  ADR-0002. The release train, test releases and freeze (ADR-0006/0007)
  stay as they are.

## Consequences

- `main` shows every commit of every branch; `git log --first-parent main`
  shows one entry per PR.
- One tool less (no release-please config/manifest), but the changelog code
  is ours to maintain (`scripts/release/plan.test.mjs`).
- The ruleset must allow merge commits (owner setting).
