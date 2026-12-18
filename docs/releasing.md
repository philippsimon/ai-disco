# Releasing

Decisions: [ADR-0006](adr/0006-release-train.md),
[ADR-0007](adr/0007-test-releases-and-freeze.md) (builds on
[ADR-0003](adr/0003-versioning-and-releases.md)). The plan itself:
[ROADMAP.md](ROADMAP.md), the website's roadmap section and the GitHub
[milestones](https://github.com/philippsimon/ai-disco/milestones).

## The idea

Small releases, one or two features each. Each release is easy to test
because little changed since the last one. Every release is first published
as a test build and released by a person.

## The plan: `site/roadmap.json`

One file holds the release plan. Each release has a `version`, a short
`title` and `summary`, the feature ids of `site/content.json` it brings and
its GitHub issues.

- `node scripts/site/roadmap.mjs` writes [ROADMAP.md](ROADMAP.md);
  `scripts/check.sh` fails if it is stale.
- The website shows the plan with the status of each release: *Released*
  when it is not newer than the version in `package.json`, *Next* for the
  first one after that, *Planned* for the rest. It updates itself when a
  release bumps the version.
- Every language in `site/i18n/*.json` translates each release under
  `content.releases["<version>"]` (checked by `scripts/site/i18n.mjs`).
- On a push to `main`, `.github/workflows/roadmap.yml` creates the milestone
  `v<version>` for each release, updates its description and puts the listed
  issues into it.

## The website follows releases

The website is deployed only for releases, built from the release tag, so it
always describes the app people can download. It shows the current release
with its change list (Features, Bug fixes, Performance from `CHANGELOG.md`)
and the roadmap. Rebuild by hand: *Actions → Website → Run workflow*
(latest release, or a tag).

## Planning a feature

1. File the ticket (GitHub issue) as usual ([scrum.md](scrum.md)).
2. Put it into a release: add the issue number (and the feature id, once
   the feature is in `site/content.json`) to `site/roadmap.json`, translate
   new release texts, run `node scripts/site/roadmap.mjs`. Or set the
   milestone on the issue directly; the JSON wins on the next sync.
3. Give the feature's PR the same milestone, so the release waits for it.
4. A new release goes at the end of `releases`; prefer one or two features
   per release over a big one.

## Builds to try

- **main-latest**: every push to `main` replaces the pre-release
  [`main-latest`](https://github.com/philippsimon/ai-disco/releases/tag/main-latest)
  with installers of that commit (`main-build.yml`). For trying changes;
  it may contain unfinished work.
- **vX.Y.Z-test**: the release candidate (below).

## How a release ships

1. Every merge to `main` updates the release branch `release/vX.Y.Z` and its
   PR (`release.yml`): it merges `main` into the branch and adds one commit
   `chore(release): vX.Y.Z` with the version bump and `CHANGELOG.md`
   (`scripts/release/plan.mjs`). The branch is never force-pushed or rebased,
   so every tested commit stays on it (ADR-0008). `release.yml` starts CI and
   the PR-title check on the release branch (commits pushed with the default
   token start no workflows by themselves).
2. `release-train.yml` runs when an issue or PR closes, when that CI
   finishes, every three hours and by hand. When **every issue and PR in the
   oldest open milestone is closed**, the release PR proposes exactly that
   version and its required checks are green, it publishes the pre-release
   **`vX.Y.Z-test`** at the release PR's head commit, with installers.
3. **Release freeze**: while a `vX.Y.Z-test` release exists, the PR-title
   check (required) fails for every other PR, so nothing else lands on
   `main`. A PR that fixes the test release gets milestone `vX.Y.Z` and may
   merge; the release PR changes, and the train publishes a new test build
   from it.
4. **A person tests and releases**: *Actions → Release (final) → Run
   workflow* with the version (`release-final.yml`). It merges the release
   PR only at exactly the tested commit and starts `release.yml`: tag
   `vX.Y.Z`, GitHub release, installers, tour video and website. Agents never
   run this workflow.
5. When all of that is done, `release.yml` deletes `vX.Y.Z-test` and its
   tag, which ends the freeze (open PRs re-run their check), and closes the
   milestone. Issues of later milestones that were already done shipped in
   this release, so they move into it.

## When the version does not match

`scripts/release/plan.mjs` bumps the minor version for `feat:` PRs and
breaking changes (before 1.0) and the patch version for `fix:`/`perf:` PRs.
If the release branch proposes another version than the milestone (only fixes
since the last release, or a milestone was skipped), the train cuts no test
release and logs a warning. Then fix the milestone (rename it to the proposed
version, or move the items). Never bump `package.json` on `main` by hand: a
version without a tag counts as released when it lands on `main`.

## By hand

- Release: *Actions → Release (final) → Run workflow* (after testing).
- Cut the test build now: *Actions → Release train → Run workflow*.
- Pause releases: add an open issue to the next milestone, or disable the
  *Release train* workflow.
- Freeze stuck after a failed release build: re-run the failed jobs of the
  *Release* run; the freeze ends when it completes.
