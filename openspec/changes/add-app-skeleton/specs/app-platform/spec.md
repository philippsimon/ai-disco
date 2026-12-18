## ADDED Requirements

### Requirement: Desktop platforms
The app SHALL build and run as a desktop application on Windows, macOS and Linux from one codebase.

#### Scenario: CI builds every platform
- **WHEN** CI runs for a pull request
- **THEN** the engine and the desktop shell build and their tests pass on Windows, macOS and Linux

### Requirement: Engine without UI
All logic that is not presentation (library, audio, analysis, light show, remote server) SHALL live in the engine crate, which SHALL build and test without a window system dependency.

#### Scenario: Engine reports its version
- **WHEN** the desktop UI starts inside the app
- **THEN** it shows the engine's name and version

#### Scenario: UI outside the app
- **WHEN** the UI runs in a plain browser without the engine
- **THEN** it shows that the engine is not connected

### Requirement: Quality gate
Every change SHALL pass `scripts/check.sh` (spec validation, type check, unit tests, web build, Rust formatting, lints and tests) before it is merged.

#### Scenario: Lint failure blocks merge
- **WHEN** `cargo clippy` reports a warning
- **THEN** the `check` job fails
