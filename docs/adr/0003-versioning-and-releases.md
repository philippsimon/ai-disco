# 0003. Versioning and releases

- Status: Accepted (taken over from the owner's AI project setup, iq-test ADR-0011); release PR merge rule superseded by 0006
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude

## Context

Users install the app on their computers; they and the maintainers need to
know which version runs and what changed.

## Decision

SemVer 2.0 with Conventional Commits and release-please:

- PR titles follow Conventional Commits (checked in CI); squash merges use
  the PR title.
- release-please keeps a release PR that writes `CHANGELOG.md`; merging it
  tags `vX.Y.Z` and creates a GitHub release. Installers for Windows, macOS
  and Linux are attached to the release once the stack is chosen.
- Stay on `0.y.z` until the first party-ready version (AI playlist, mixing,
  light show and phone remote work end to end); then `1.0.0`.
- The release PR is merged by the Scrum master role or the owner, not
  auto-merged.

## Consequences

Every PR title must be a Conventional Commit. The release type is `simple`
until the stack decides where the version lives (e.g. `package.json`,
`Cargo.toml`).
