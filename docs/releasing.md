# Releasing

Decision: [ADR-0006](adr/0006-release-train.md) (builds on
[ADR-0003](adr/0003-versioning-and-releases.md)). The plan itself:
[ROADMAP.md](ROADMAP.md), the website's roadmap section and the GitHub
[milestones](https://github.com/philippsimon/ai-disco/milestones).

## The idea

Small releases, one or two features each, shipped as soon as they are done.
Each release is easy to test because little changed since the last one.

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

## How a release ships (automatic)

1. Every merge to `main` updates the release PR of release-please (version
   bump from the Conventional Commits, `CHANGELOG.md`).
2. `release.yml` starts CI and the PR-title check on the release branch
   (commits pushed with the default token start no workflows by
   themselves), so the release PR gets the required checks.
3. `release-train.yml` runs when an issue or PR closes, when CI on the
   release branch finishes, and every three hours. When **every issue and PR
   in the oldest open milestone is closed** and the release PR proposes
   exactly that version, it squash-merges the release PR. The main ruleset
   still requires green checks; a pending or red release PR is retried on
   the next run.
4. It then starts `release.yml` on `main`: release-please tags `vX.Y.Z` and
   publishes the GitHub release, installers for Windows, macOS and Linux and
   the tour video are attached, and `pages.yml` rebuilds the website from the
   tag.
5. `close-milestone` closes the milestone. Issues of later milestones that
   were already done shipped in this release, so they move into it.

## When the version does not match

release-please bumps the minor version for `feat:` commits and the patch
version for `fix:` commits (`bump-minor-pre-major`). If the release PR
proposes another version than the milestone (only fixes since the last
release, or a milestone was skipped), the train does not merge and logs a
warning. Then either merge the release PR by hand for a patch release, or
add a `Release-As: x.y.z` footer to a commit, or fix the milestone.

## By hand

- Release now: merge the release PR (the train does the same).
- Run the train: *Actions → Release train → Run workflow*.
- Pause releases: add an open issue to the next milestone, or disable the
  *Release train* workflow.
