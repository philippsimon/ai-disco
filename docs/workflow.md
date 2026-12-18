# Development workflow

## Spec-driven with OpenSpec

```
openspec new change add-foo            # scaffold openspec/changes/add-foo
# write proposal.md, specs/<capability>/spec.md, design.md, tasks.md
openspec validate add-foo --strict
# implement, ticking tasks in tasks.md
openspec archive add-foo -y            # merges spec deltas into openspec/specs
```

## Parallel work with git worktrees

Each change gets its own branch and worktree so several agents can work at
the same time without stepping on each other.

```
scripts/worktree.sh new 12 add-foo  # branch feature/12-add-foo in ../ai-disco-worktrees/add-foo
cd ../ai-disco-worktrees/add-foo
# ... work, commit ...
scripts/worktree.sh pr add-foo      # push, open PR "Closes #12", move ticket to In review
scripts/worktree.sh list
```

The PR is merged automatically when CI is green and a reviewer approved
(ADR-0002, [scrum.md](scrum.md)). `scripts/worktree.sh merge` is a local
fallback and only works while `main` is unprotected.

## Branches

- `main` – integration; releases are tagged from it.
- `<type>/<issue>-<change-id>` – one per ticket, deleted after merge, e.g.
  `feature/40-dmx-preview` or `fix/51-crossfade-click`. Type is a Conventional
  Commit type (feature, fix, docs, ci, build, chore, refactor, test, perf); the
  slug is lowercase words joined by `-`. The issue number comes first so the
  ticket is visible in the branch name and URL. The `traceability` check in
  `pr-title.yml` enforces this; only Dependabot and release branches (`release/vX.Y.Z`) and
  PRs opened before the convention are exempt.

## Traceability

Issue → branch → commits → PR → merge commit on `main` are linked:

- **Branch**: `<type>/<issue>-<slug>` names the issue, and `worktree.sh new`
  creates it with `gh issue develop`, which links it to the issue
  (*Development* section on the issue).
- **Commits**: the `commit-msg` hook in `scripts/git-hooks/` adds a
  `Refs: #<issue>` trailer when a message does not mention the issue
  (`git config core.hooksPath scripts/git-hooks`, done by `worktree.sh new`).
- **PR**: the description contains `Closes #<issue>` (or `Refs #<issue>`), which
  is what makes GitHub link the PR to the issue and close it on merge. CI checks
  that the number matches the branch.
- **`main`**: PRs merge with a merge commit (`Merge pull request #44 from
  ...`, body = PR title), so every branch commit stays on `main` unchanged.
  Branches are never rewritten: no force-push, no rebase, no squash; update a
  branch with `git merge origin/main` (ADR-0008).

GitHub does not link a branch to an issue by its name alone: only branches
created through the issue (`gh issue develop` or the issue's *Create a branch*
button) are listed there. Otherwise the link shows up once the PR (or a commit
with `#<issue>`) is pushed.

## Versions

SemVer tags `vX.Y.Z`, `CHANGELOG.md` and GitHub releases come from
`scripts/release/plan.mjs`, which reads the PR titles of the merge commits on
`main` since the last release (ADR-0003, ADR-0008). Use Conventional Commit PR
titles.

## CI/CD

CI checks only the parts a pull request touches. The `changes` job in
`.github/workflows/ci.yml` maps changed files to parts, and
`scripts/check.sh <parts>` runs their checks:

| Part | Files | Checks |
| --- | --- | --- |
| `site` | `site/`, `scripts/site/`, `src/shared/`, README, CHANGELOG, roadmap | site typecheck, tests, build, README/i18n/roadmap checks |
| `pwa` | `src/remote/`, `src/guest/`, `src/video/`, `src/shared/`, `remote.html`, `guest.html`, `video.html` | app typecheck, PWA tests, `vite build` |
| `app` | `crates/`, `src-tauri/`, `Cargo.*`, `src/desktop/`, `src/shared/`, `index.html` | desktop UI tests, `vite build`, Rust fmt/clippy/tests, Windows + macOS builds |
| `specs` | `openspec/` | `openspec validate` |

Shared build files (`package*.json`, `vite.config.ts`, `tsconfig*.json`,
`scripts/check.sh`, the CI workflow and setup action) select every part, and
so do pushes to `main` and manual runs. Jobs of untouched parts are skipped
with `if:`; GitHub reports a skipped job as successful, so the required checks
still pass. (A workflow-level `paths:` filter would leave them pending and
block the merge.)

`.github/workflows/ci.yml` runs `scripts/check.sh` on every push and pull
request with the Windows and macOS builds.
`pr-title.yml` checks Conventional Commit PR titles, `release.yml` maintains
the release PR, `project-sync.yml` mirrors labels to the project board and
`claude-review.yml` runs an optional automatic review. The macOS build can
run on the owner's Mac when it is online: see
[self-hosted-runner.md](self-hosted-runner.md). Dependabot
(`.github/dependabot.yml`) opens weekly PRs for actions, npm and Cargo
updates; check CI logs for new warnings when they land.
