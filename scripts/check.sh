#!/usr/bin/env bash
# Everything that gates a merge. CI runs this script; run it before a PR.
# Usage: scripts/check.sh [area ...]
#   areas: site (website), pwa (LAN pages: remote, guest, video screens), app (desktop UI,
#   Tauri shell, Rust engine). No area = all. CI passes only the areas a change
#   touches (.github/workflows/ci.yml); specs = OpenSpec only (validated with
#   every web area too). --web-only = site pwa + desktop UI, --rust-only = Rust.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
export OPENSPEC_TELEMETRY=0

areas=" ${*:-site pwa app} "
areas="${areas/ --web-only / site pwa ui }"
areas="${areas/ --rust-only / rust }"
areas="${areas/ app / ui rust }"
has() { [[ "$areas" == *" $1 "* ]]; }
run() { echo "::group::$*"; "$@"; echo "::endgroup::"; }

if has site || has pwa || has ui || has specs; then
  [ -d node_modules ] || npm ci
  run npx openspec validate --all --strict
fi

if has pwa || has ui; then
  dirs=(src/shared)
  has pwa && dirs+=(src/remote src/guest src/video)
  has ui && dirs+=(src/desktop)
  run npx vue-tsc --noEmit -p tsconfig.app.json
  run npx tsc --noEmit -p tsconfig.node.json
  run npx vitest run "${dirs[@]}"
  run npm run build
fi

if has site; then
  run npx vue-tsc --noEmit -p tsconfig.site.json
  run npx vitest run site/src scripts/release
  run npm run site:build:web
  run node scripts/site/readme.mjs --check
  run node scripts/site/i18n.mjs
  run node scripts/site/roadmap.mjs --check
fi

if has rust; then
  run cargo fmt --all --check
  run cargo clippy --workspace --all-targets -- -D warnings
  run cargo test --workspace
fi
