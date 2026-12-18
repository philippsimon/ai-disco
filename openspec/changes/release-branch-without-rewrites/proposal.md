# Proposal: Release branch without rewrites, merge commits

## Why

release-please force-pushed its release branch, so the commit of
`v0.2.0-test` was no longer on any branch, and squash merges dropped the
branch commits from `main`. The owner decided that branches are never
rewritten and commits are never squashed (issue #72, ADR-0008).

## What Changes

- `scripts/release/plan.mjs` (+ tests): next version and release notes from the
  first-parent history of `main`; `--write` bumps package.json,
  package-lock.json, Cargo.toml, Cargo.lock and CHANGELOG.md.
- `release.yml`: replaces release-please. Keeps `release/vX.Y.Z` and its PR up
  to date by merging `main` and adding a `chore(release)` commit, never by
  force-push; publishes the tag when the release PR merged.
- `release-train.yml`, `release-final.yml`, `pr-title.yml`, `ci.yml`,
  `recheck-freeze.yml`: work with `release/vX.Y.Z`; final release merges with
  a merge commit.
- Remove `release-please-config.json` and `.release-please-manifest.json`.
- ADR-0008, AGENTS.md, docs (workflow, scrum, releasing).

## Capabilities

### New Capabilities

- `release-branch`: how the release branch and version are produced and how
  pull requests merge.

### Modified Capabilities

None (`release-plan` and `release-testing` are not archived yet).

## Impact

One dependency less (release-please action). The owner switches the `main`
ruleset to allow merge commits and disallow squash.
