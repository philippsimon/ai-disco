## ADDED Requirements

### Requirement: Branches are never rewritten
Pull requests SHALL merge into `main` with a merge commit. No workflow or agent SHALL force-push, rebase or squash a pushed branch; `main` SHALL be brought into a branch by merging.

#### Scenario: PR merges
- **WHEN** a green pull request with three commits is merged
- **THEN** `main` gets a merge commit and all three commits stay unchanged

### Requirement: Release branch only grows
The release branch `release/vX.Y.Z` SHALL only receive new commits: merges of `main` and a release commit with the version files and `CHANGELOG.md`. Every commit a test release was built from SHALL stay reachable from it.

#### Scenario: Fix after a test release
- **WHEN** a fix merges into `main` after `v0.2.0-test` was built
- **THEN** `release/v0.2.0` gets `main` merged in plus a new release commit, and the commit of the old test build is still on the branch

### Requirement: Version from PR titles
The next version SHALL be derived from the Conventional Commit PR titles merged since the last release tag: breaking changes bump the minor version before 1.0 (major after), `feat` the minor and `fix`/`perf` the patch version. Without such a change no release branch SHALL be created.

#### Scenario: Features merged
- **WHEN** `feat:` and `fix:` PRs merged since `v0.1.0`
- **THEN** the release branch is `release/v0.2.0` and its CHANGELOG lists them under Features and Bug fixes
