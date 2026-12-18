# Scrum workflow

How work moves from idea to `main`. Decision: [ADR-0002](adr/0002-scrum-workflow.md).
Versioning: [ADR-0003](adr/0003-versioning-and-releases.md).

## Roles

Humans own the goal; agents own the execution. One agent session holds one
role at a time.

| Role | Who | Responsibilities |
| --- | --- | --- |
| **Product owner** | Philipp | Sets goals and priorities, accepts `Proposed` ADRs, accepts the sprint result. |
| **Scrum master / orchestrator** | Coordinator agent | Grooms the backlog, checks Definition of Ready, moves tickets to Ready, starts up to 4 developer agents, keeps the WIP limit, unblocks, runs the sprint review and keeps the release plan (`docs/releasing.md`); releases ship automatically (ADR-0006). |
| **Developer** (max. 4 in parallel) | Agent per ticket | Writes the OpenSpec change, implements it in its own worktree, writes unit + e2e tests, opens the PR. Never reviews or merges its own PR. |
| **Reviewer** | Separate agent (or the Claude review workflow) | Reviews every PR against the checklist below; approves or requests changes; enables auto-merge on approval. Never the PR's author. |
| **QA / test engineer** | Reviewer agent, same pass | Runs `scripts/check.sh`, checks test coverage of every spec scenario, checks the CI matrix for all three OSes. |
| **Audio & lighting reviewer** | Reviewer agent, for `area:audio` / `area:lights` tickets | Audio and DMX loops off the UI thread, no dropouts or frame jitter, safe light output (strobe limits), no copyrighted media committed. |
| **UI & accessibility reviewer** | Reviewer agent, for `area:ui` / `area:remote` tickets | Usable on a phone in a dark room, keyboard use, accessible names, colour not the only cue. |

Specialist reviews are checklists the reviewer applies when the ticket's
`area:*` label calls for them, not extra sessions, so review stays one step.

## Board

GitHub Project "AI Disco" (board view grouped by Status). The `status:*`
label on an issue is the source of truth; the `project-sync` workflow mirrors
it to the board.

| Column | Label | Meaning |
| --- | --- | --- |
| Backlog | `status:backlog` | Captured, not yet refined or still blocked. |
| Ready | `status:ready` | Meets Definition of Ready, all blockers closed. |
| In progress | `status:in-progress` | A developer agent works on it (max. 4). |
| In review | `status:in-review` | PR open, CI running, reviewer assigned. |
| Done | issue closed | PR merged (`Closes #n`). |

Other labels:

- `priority:P0` essential / blocks others → `P1` core → `P2` important → `P3` nice to have.
- `type:story`, `type:task`, `type:bug`, `type:epic`.
- `area:ai`, `area:library`, `area:audio`, `area:analysis`, `area:lights`, `area:ui`, `area:remote`, `area:infra`, `area:docs`.
- `size:S` (< ½ day of agent work), `size:M`, `size:L` (split it if possible).

## Dependencies

- Native relation: *Relationships → Blocked by* on the issue (REST:
  `POST /repos/{owner}/{repo}/issues/{n}/dependencies/blocked_by`).
- Plus a line `Blocked by: #12, #14` in the ticket body so it is readable
  everywhere.
- Epics (`type:epic`) group tickets as sub-issues.
- `scripts/ticket.sh next` lists tickets that are Ready, unblocked and
  sorted by priority: that is the pull order.

## Definition of Ready

- User story or task with acceptance criteria (become spec scenarios).
- Priority, size and area labels set; dependencies recorded.
- OpenSpec change id named (`add-…`, `fix-…`).
- All blockers closed; no file overlap with tickets already In progress.

## Definition of Done

- OpenSpec change complete and validated; archived after merge.
- `scripts/check.sh` green locally and in CI.
- Reviewer approved (checklist below); review comments resolved.
- Website sources updated if a feature or the UI changed (`site/content.json`,
  `site/tour.json`, `site/demo/fixtures.json`; see AGENTS.md).
- PR title is a Conventional Commit; PR merged; issue closed.

## Flow for one ticket

1. **Orchestrator** picks the top of `scripts/ticket.sh next`, sets
   `status:in-progress`, starts a developer agent with the ticket number.
2. **Developer**: `scripts/worktree.sh new <issue> <change-id>`, writes the OpenSpec
   change (`openspec new change <change-id>`), implements, tests with a
   commits small Conventional Commits.
3. **Developer**: `scripts/worktree.sh pr <change-id>`: pushes, opens
   the PR with `Closes #<issue>`, sets `status:in-review`.
4. **CI** runs `check` and the PR-title lint.
5. **Reviewer** agent reviews (checklist below). Changes requested → the
   developer fixes on the same branch. Approved → reviewer enables
   auto-merge (merge commit, never squash).
6. **GitHub** merges when required checks are green; the issue closes; the
   orchestrator archives the OpenSpec change (`openspec archive <id> -y`, as
   a `chore:` PR batched per sprint) and starts the next ticket.

## Review checklist

- Spec scenarios ↔ tests: every scenario has a unit or e2e test.
- Code rules from AGENTS.md: timing-critical loops off the UI thread,
  reproducible analysis, no secrets in the repo.
- No copyrighted audio, lyrics or artwork; licences of new dependencies fit.
- Accessibility: real buttons, accessible names, colour not the only cue.
- No unrelated changes; no new dependency without a reason.

## Sprints

- One week, milestone `Sprint N`.
- **Planning** (orchestrator, owner confirms): pull the highest-priority
  Ready tickets that fit four parallel lanes.
- **Daily**: orchestrator checks the board, unblocks, keeps WIP ≤ 4.
- **Review**: merge the release PR (new version + changelog), post the
  release notes to the owner.
- **Retro**: one or two process improvements as `type:task` tickets.

## Speed rules

- Essentials first: all P0 before any P1 starts, unless a lane would idle.
- Split anything `size:L`. Small PRs are reviewed and merged faster.
- Keep the four lanes on different modules (e.g. audio, analysis, lights,
  remote) to avoid merge conflicts.
- Shared-file changes (core types, events, protocol) are their own P0
  tickets, done before the parallel work.
- Reviewer turnaround beats new work: an agent finishing a ticket reviews
  open PRs before pulling a new one.

## One-time setup (owner)

GitHub Projects can only be changed through GraphQL, which agent sessions
cannot use. Once:

1. Create a project: GitHub → your profile → Projects → New project →
   template **Board**, name "AI Disco". Note its number from the URL.
2. In the project's Status field, set the options to: Backlog, Ready,
   In progress, In review, Done. Add a single-select field **Priority** with
   P0, P1, P2, P3.
3. Create a classic personal access token with scopes `repo` and `project`
   and add it as repository secret `PROJECT_TOKEN`
   (Settings → Secrets and variables → Actions).
4. Add repository variable `PROJECT_NUMBER` with the project number.
5. Run the workflow "Project sync" once (Actions → Project sync → Run
   workflow) to put all existing issues on the board.
6. Settings → General → Pull Requests: tick **Allow auto-merge** and
   **Automatically delete head branches**.
7. Settings → Branches → Add classic branch protection rule for `main`:
   **Require a pull request before merging** (0 approvals, since agents
   push as the owner), **Require status checks to pass**: `check` and
   `conventional-commit`, and **Do not allow bypassing the above settings**
   (otherwise admin pushes skip the gate).
8. Settings → Actions → General → Workflow permissions: tick **Allow GitHub
   Actions to create and approve pull requests** (needed by `release.yml`
   to open the release PR if `PROJECT_TOKEN` is not set).

Agent sessions cannot change repository settings, so steps 6–8 are yours too.

The same token lets the release workflow open release PRs that trigger CI.

Optional: add `CLAUDE_CODE_OAUTH_TOKEN` (or `ANTHROPIC_API_KEY`) as a secret
to run an automatic Claude review on every PR in addition to the reviewer
agent.
