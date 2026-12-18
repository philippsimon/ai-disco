# Proposal: Test releases, manual final release, release freeze

## Why

The owner wants every version tested before it is released: first as
`x.y.z-test`, then released by a person. `main` should always be available as
the latest build, and nothing else should be merged while a release is
pending or being built. Applies from v0.2.0 (issue #52).

## What Changes

- `main-build.yml`: pre-release `main-latest` with installers on every push to `main`.
- `installers.yml`: reusable installer build (Windows, macOS, Linux) into a given release.
- `release-train.yml`: publishes `vX.Y.Z-test` instead of merging the release PR.
- `release-final.yml`: the owner's manual step; merges the release PR at the tested commit.
- `release.yml`: website as part of the release run; `finish` removes the test release
  and closes the milestone after installers, video and website succeeded.
- `pr-title.yml`: release freeze step; `recheck-freeze.yml` re-runs open PRs' checks.
- `ci.yml`: starts the release train when CI on the release branch finishes.
- ADR-0007, `docs/releasing.md`, AGENTS.md.

## Capabilities

### New Capabilities

- `release-testing`: test builds, manual release and the release freeze.

### Modified Capabilities

None (`release-plan` of add-release-plan is not archived yet; its automatic
merge is replaced by this change, see ADR-0007).

## Impact

No new dependencies. Every push to `main` builds installers on three OSes.
