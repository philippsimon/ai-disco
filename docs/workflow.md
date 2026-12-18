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
scripts/worktree.sh new add-foo     # branch feature/add-foo in ../ai-disco-worktrees/add-foo
cd ../ai-disco-worktrees/add-foo 
# ... work, commit ...
scripts/worktree.sh pr add-foo 12   # push, open PR "Closes #12", move ticket to In review
scripts/worktree.sh list
```

The PR is merged automatically when CI is green and a reviewer approved
(ADR-0002, [scrum.md](scrum.md)). `scripts/worktree.sh merge` is a local
fallback and only works while `main` is unprotected.

## Branches

- `main` – integration; releases are tagged from it.
- `feature/<change-id>` – one per OpenSpec change and ticket, deleted after merge.

## Versions

SemVer tags `vX.Y.Z`, `CHANGELOG.md` and GitHub releases come from
release-please (ADR-0003). Use Conventional Commit PR titles.

## CI/CD

CI checks only the parts a pull request touches. The `changes` job in
`.github/workflows/ci.yml` maps changed files to parts, and
`scripts/check.sh <parts>` runs their checks:

| Part | Files | Checks |
| --- | --- | --- |
| `site` | `site/`, `scripts/site/`, `src/shared/`, README, CHANGELOG, roadmap | site typecheck, tests, build, README/i18n/roadmap checks |
| `pwa` | `src/remote/`, `src/guest/`, `src/shared/`, `remote.html`, `guest.html` | app typecheck, PWA tests, `vite build` |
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
