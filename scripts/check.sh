#!/usr/bin/env bash
# Everything that gates a merge. CI runs this script; run it before a PR.
# Extend it with the stack's type check, tests and build once ADR-0004 is accepted.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export OPENSPEC_TELEMETRY=0
npx --yes @fission-ai/openspec@2 validate --all --strict
