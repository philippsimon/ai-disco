# Design

## Version and notes

`plan.mjs` reads `git log --first-parent <last vX.Y.Z tag>..HEAD`. A merge
commit "Merge pull request #N from ..." carries the PR title as the first body
line; older squash commits "title (#N)" are read too. The highest bump wins
(breaking → minor before 1.0, `feat` → minor, `fix`/`perf` → patch); without
such a commit no release is planned. Notes use the same `## [x.y.z](compare)
(date)` / `### Features` layout as before, so `site/src/changelog.ts` keeps
working.

## Release branch

`release.yml` on every push to `main`:

1. `plan`: if `package.json` has a version without tag, the release PR was
   just merged → `publish` tags it and the existing release jobs run.
2. Otherwise `release-branch`: `release/vX.Y.Z` is created from `main` once;
   later runs `git merge origin/main` into it, run `plan.mjs --write` and
   commit `chore(release): vX.Y.Z`. Push without force. A release branch of an
   older planned version (e.g. after a bump from patch to minor) is closed and
   deleted, never rewritten.
3. CI and the PR-title check are dispatched for the branch when the push came
   from the default token.

## Merging

`release-final.yml` and agent auto-merge use `merge_method: merge`. The
ruleset allows only merge commits.
