# Tasks

- [x] 1. `installers.yml` reusable build; `main-build.yml` for `main-latest`
- [x] 2. `release-train.yml` cuts `vX.Y.Z-test`; `ci.yml` starts it after release-branch CI
- [x] 3. `release-final.yml` manual release at the tested commit
- [x] 4. `release.yml`: website in the run, `finish` removes the test release, `unfreeze`
- [x] 5. Release freeze step in `pr-title.yml`, `recheck-freeze.yml`
- [x] 6. ADR-0007, `docs/releasing.md`, AGENTS.md, roadmap
