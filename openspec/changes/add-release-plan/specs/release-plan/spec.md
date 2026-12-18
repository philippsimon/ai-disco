## ADDED Requirements

### Requirement: Release plan
The project SHALL keep its release plan in one file that lists small releases (version, title, summary, features, issues) and SHALL publish it as `docs/ROADMAP.md`, as GitHub milestones and on the website. Every website language SHALL translate the plan.

#### Scenario: Plan changes
- **WHEN** a release or issue is added to the plan and merged to `main`
- **THEN** ROADMAP.md, the milestone `v<version>` with its issues and the website roadmap show it

#### Scenario: Stale roadmap document
- **WHEN** the plan changes but `docs/ROADMAP.md` was not regenerated
- **THEN** `scripts/check.sh` fails

#### Scenario: Missing translation
- **WHEN** a release has no title or summary in one of the website languages
- **THEN** the translation check fails

### Requirement: Release status on the website
The website SHALL mark each planned release as released, next or planned, derived from the app version it was built with.

#### Scenario: Release published
- **WHEN** a release bumps the app version to the planned version and the site is rebuilt
- **THEN** that release shows as released and the following one as next

### Requirement: Current release on the website
The website SHALL be deployed only for releases, built from the release tag, and SHALL show the current release with its user-facing change list (features, fixes, performance) from the changelog and a link to the full release notes.

#### Scenario: New release
- **WHEN** a release is published
- **THEN** the website is rebuilt from its tag and lists that release's changes above the roadmap

#### Scenario: Commit between releases
- **WHEN** a pull request is merged to `main` without a release
- **THEN** the website does not change

### Requirement: Automatic release train
A release SHALL be prepared without manual steps once every issue and pull request in the oldest open release milestone is closed, the release PR proposes that milestone's version and its required checks are green. Since add-test-releases (ADR-0007) this publishes a test build, and a person makes the final release.

#### Scenario: Milestone done
- **WHEN** the last open item of the next milestone closes and the release PR's checks are green
- **THEN** the test build vX.Y.Z-test is published; after the owner's final release the version is tagged and released with installers and the tour video, and the milestone is closed

#### Scenario: Checks not green yet
- **WHEN** the milestone is done but the release PR's checks are pending or failing
- **THEN** nothing is published and the train tries again on the next event

#### Scenario: Version mismatch
- **WHEN** the release PR proposes a different version than the milestone
- **THEN** the train publishes nothing and reports a warning

#### Scenario: Release PR has no CI
- **WHEN** release-please pushes a new release PR commit with the default token
- **THEN** CI and the PR-title check are started for that commit so the required checks report
