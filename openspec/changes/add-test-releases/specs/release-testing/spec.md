## ADDED Requirements

### Requirement: Latest main build
Every push to `main` SHALL replace the pre-release `main-latest` with installers for Windows, macOS and Linux built from that commit. It SHALL never be marked as the latest release.

#### Scenario: Change merged
- **WHEN** a pull request is merged to `main`
- **THEN** `main-latest` points to the new commit and gets its installers

### Requirement: Test release before every release
When every issue and pull request of the next milestone is closed, the release PR proposes that version and its required checks are green, the project SHALL publish the pre-release `vX.Y.Z-test` with installers from the release PR's head instead of releasing.

#### Scenario: Milestone done
- **WHEN** the last item of milestone `v0.2.0` closes and the release PR for 0.2.0 is green
- **THEN** `v0.2.0-test` is published as a pre-release and nothing is merged

#### Scenario: Release PR changes
- **WHEN** a fix lands and the release PR gets a new head
- **THEN** `v0.2.0-test` is replaced by a build of the new head once its checks are green

### Requirement: Manual final release
A version SHALL be released only by a person running the final release workflow with the tested version. It SHALL merge the release PR only at the commit of the test release; afterwards the test release and its tag SHALL be removed once installers, video and website are built.

#### Scenario: Owner releases
- **WHEN** the owner runs the final release for 0.2.0 and the release PR is still at the tested commit
- **THEN** v0.2.0 is tagged and released with installers, video and website, and `v0.2.0-test` is deleted

#### Scenario: Untested changes
- **WHEN** the release PR changed after the test build
- **THEN** the final release refuses and asks to test the new build

### Requirement: Release freeze
While a `vX.Y.Z-test` release exists, the required PR check SHALL fail for every pull request that does not have milestone `vX.Y.Z`, and open pull requests SHALL be re-checked when the freeze starts and ends.

#### Scenario: Feature PR during a test
- **WHEN** `v0.2.0-test` exists and a PR for v0.3.0 is ready
- **THEN** its PR-title check fails with a freeze message until v0.2.0 is released

#### Scenario: Fix for the test build
- **WHEN** a PR has milestone `v0.2.0` during the freeze
- **THEN** it passes the freeze and can be merged
