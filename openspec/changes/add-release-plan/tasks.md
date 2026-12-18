# Tasks

## 1. Plan
- [x] 1.1 `site/roadmap.json` with releases v0.1.0 to v0.4.0 and "later"
- [x] 1.2 `scripts/site/roadmap.mjs`: ROADMAP.md, `--check`, `--sync`; check in `scripts/check.sh`
- [x] 1.3 Milestones v0.1.0 to v0.4.0 with issues and PRs; `roadmap.yml` keeps them in sync

## 2. Website
- [x] 2.1 Roadmap section with release status from the built version
- [x] 2.2 Translations for every language, checked by `scripts/site/i18n.mjs`
- [x] 2.3 Current release with its change list; `pages.yml` builds only releases, from the tag
- [x] 2.4 Unit tests for version comparison and release status

## 3. Release automation
- [x] 3.1 Release PR checks via workflow_dispatch (`release.yml`, `pr-title.yml`)
- [x] 3.2 `release-train.yml` merges the release PR when its milestone is done
- [x] 3.3 `close-milestone` closes the milestone and moves early-shipped items

## 4. Docs
- [x] 4.1 ADR-0006, `docs/releasing.md`, AGENTS.md, scrum.md
