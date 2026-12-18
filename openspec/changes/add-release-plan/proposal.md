# Proposal: Release plan and release train

## Why

The owner wants new features released regularly in small steps, so each
release needs little testing, and a release plan that is visible on GitHub
and on the website. Until now the release PR waited for a person and got no
CI, so it could not even be merged.

## What Changes

- `site/roadmap.json`: the release plan (version, title, summary, feature ids,
  issues per release, plus a "later" section).
- `scripts/site/roadmap.mjs`: writes `docs/ROADMAP.md` (checked in
  `scripts/check.sh`) and, with `--sync`, makes the GitHub milestones match
  the plan (`.github/workflows/roadmap.yml`).
- Website: deployed only for releases, from the release tag; shows the
  current release with its change list from `CHANGELOG.md`.
- Website: a roadmap section with the status of each release (released, next,
  planned) derived from the built version, translated into every language.
- `release.yml`: starts CI and the PR-title check for the release PR; closes
  the milestone of a published release and moves early-shipped issues into it.
- `release-train.yml`: merges the release PR when the oldest open milestone is
  done and the versions match, then starts the release and website builds.
- ADR-0006, `docs/releasing.md`, AGENTS.md and scrum.md describe the process.

## Capabilities

### New Capabilities

- `release-plan`: the release plan, where it is shown and how releases ship.

### Modified Capabilities

None.

## Impact

No new dependencies. The release train uses the default token; the main
ruleset's required checks still gate every release.
