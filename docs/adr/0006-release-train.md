# 0006. Release train: small releases, shipped when their milestone is done

- Status: Accepted; automatic merge of the release PR superseded by 0007
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude

## Context

Philipp asked for a release plan and for regular, small releases, so each
one needs little testing, documented on GitHub and on the website.
ADR-0003 left the release PR to a person, so releases waited for someone to
merge it; the release PR also got no CI because the default token cannot
trigger workflows, so the main ruleset blocked it.

## Options

### A: Release on a fixed schedule (e.g. weekly)
Predictable, but a release may hold half-finished work or nothing at all.

### B: Release after every feature merge
Smallest steps, but versions say nothing about what is in them and there is
no plan to show.

### C: Release train per milestone (chosen)
A plan file lists small releases (one or two features each); each is a
GitHub milestone. When everything in the next milestone is closed, the
release ships automatically.

## Decision

Option C. `site/roadmap.json` is the plan; it drives `docs/ROADMAP.md`, the
milestones and the website. `release-train.yml` merges the release PR when
the oldest open milestone is done and the release PR proposes its version;
green required checks are still enforced by the main ruleset. This replaces
ADR-0003's rule that the release PR is not auto-merged. The owner's standing
instruction is to merge PRs automatically once CI is green.
Details: [docs/releasing.md](../releasing.md).

## Consequences

- Every feature PR and issue should carry its release milestone, otherwise
  the release does not wait for it.
- Releases need no person; pausing one means leaving an issue open in its
  milestone or disabling the workflow.
- Versions follow the plan as long as each release brings at least one
  `feat:`; otherwise the train only warns and a person decides.
