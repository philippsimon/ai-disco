# Design

- The test tag points at the release PR's head, which already carries the
  new version and changelog, so the tested build equals the release build.
  `release-final.yml` merges with `sha` = tested commit; any later change to
  the release PR makes it refuse until the train has cut a new test build.
- The freeze is a step in the required `conventional-commit` job, so it needs
  no ruleset change. It reads the releases list: a `vX.Y.Z-test` tag means
  frozen. PRs with milestone `vX.Y.Z` are exempt (fixes for the test build).
  The `milestoned` event re-runs it when a milestone is set.
- Freeze changes do not re-trigger PR checks by themselves, so
  `recheck-freeze.yml` re-runs the latest PR-title run of every open PR when a
  test release appears and when it is removed.
- The test release is removed only after installers, tour video and website
  of the final release succeeded, so the freeze also covers the release
  build. A failed job keeps the freeze until it is re-run.
- Releases and tags are created with the default token, which starts no
  workflows; installers are built in the same run via a reusable workflow
  that uploads to the release by id (`tauri-action` `releaseId`).
- `main-latest` is not semver, and release-please reads the current version
  from its manifest, so neither test nor main tags affect version bumps.
