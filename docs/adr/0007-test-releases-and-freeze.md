# 0007. Test releases, manual final release and release freeze

- Status: Accepted
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude

## Context

ADR-0006 shipped a release automatically once its milestone was done.
Philipp asked (2026-12-18) that every version is first published as
`x.y.z-test`, that only a person releases it for real after testing, that the
test tag is then removed, that `main` is always available as the latest build
under Releases, and that nothing else is merged while a release is pending or
being built (merges would also take the runners from the release build).

## Decision

- `main-build.yml` keeps the pre-release `main-latest` with installers of the
  newest `main`.
- `release-train.yml` no longer merges the release PR. When the milestone is
  done, the release PR proposes its version and checks are green, it
  publishes the pre-release `vX.Y.Z-test` at the release PR's head.
- `release-final.yml` (workflow_dispatch, run by the owner) merges the release
  PR only at the tested commit; `release.yml` then builds installers, video
  and website and, when all succeeded, removes `vX.Y.Z-test`.
- Release freeze: while `vX.Y.Z-test` exists, the required PR-title check fails
  for PRs without milestone `vX.Y.Z`, so only fixes for the release can land.
- Applies from v0.2.0; v0.1.0 was released directly.

Details: [docs/releasing.md](../releasing.md).

## Consequences

- A release needs one click by the owner; nothing reaches users untested.
- Feature work can continue on branches during the freeze but waits to
  merge; a long test phase delays other merges.
- A failed release build keeps the freeze until its jobs are re-run.
