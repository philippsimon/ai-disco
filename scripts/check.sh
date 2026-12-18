#!/usr/bin/env bash
# Everything that gates a merge. CI runs this script; run it before a PR.
# Usage: scripts/check.sh [--rust-only|--web-only]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export OPENSPEC_TELEMETRY=0
mode="${1:-all}"

if [ "$mode" != "--rust-only" ]; then
  [ -d node_modules ] || npm ci
  npx openspec validate --all --strict
  npm run typecheck
  npm run test:unit
  npm run build
  npm run site:build:web
  node scripts/site/readme.mjs --check
  node scripts/site/i18n.mjs
  node scripts/site/roadmap.mjs --check
fi

if [ "$mode" != "--web-only" ]; then
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
fi
