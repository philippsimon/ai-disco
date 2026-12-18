# Design: Release plan and release train

## One source

`site/roadmap.json` is the plan. Milestones are synced from it (create,
describe, assign issues; never close), `docs/ROADMAP.md` is generated from
it, and the website reads it at build time. The released state is not stored
anywhere: the website compares each version with `package.json`, which
release-please bumps, so no file has to change when a release ships.
ROADMAP.md links to the milestones for live progress instead of listing
statuses, so it never goes stale by itself and feature PRs that only touch
`site/content.json` cannot break its check.

## Release PR checks without a personal token

Commits pushed by `GITHUB_TOKEN` start no workflows, but a
`workflow_dispatch` sent with it does. Check runs belong to the commit, so
dispatching `ci.yml` and `pr-title.yml` on the release branch satisfies the
required checks. The PR-title job keeps its name and checks the release PR's
title on dispatch. The dispatch runs once per head commit (skipped when a
`check` run already exists), and not at all when `PROJECT_TOKEN` is set.

## Release train

Triggered by closed issues and PRs, milestone changes, finished CI or
PR-title runs on the release branch, a three-hourly schedule and by hand.
It takes the oldest open `vX.Y.Z` milestone; with no open items and a release
PR titled with the same version it squash-merges at the PR's head SHA. A
merge failure (checks pending or red) is logged and retried by the next
event. Because the merge itself starts no workflows, the train dispatches
`release.yml` and `pages.yml` on `main`.

## Shipped early

A feature of a later milestone may land before the current release ships;
it then goes out with it. `close-milestone` moves such closed issues and
merged PRs into the published milestone, so the milestones tell the truth.
