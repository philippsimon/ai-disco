#!/usr/bin/env bash
# Manage feature worktrees. See docs/workflow.md and docs/adr/0002-*.
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
WT_BASE="$(dirname "$ROOT")/$(basename "$ROOT")-worktrees"
cmd="${1:-}"; id="${2:-}"

usage() { echo "usage: $0 {new|pr|merge|remove|list} [change-id] [issue]"; exit 1; }

case "$cmd" in
  new)
    [ -n "$id" ] || usage
    mkdir -p "$WT_BASE"
    git -C "$ROOT" worktree add -b "feature/$id" "$WT_BASE/$id" main
    echo "Worktree ready: $WT_BASE/$id (branch feature/$id)"
    ;;
  pr)
    # Push the branch and open a PR that closes the ticket (ADR-0002).
    # usage: worktree.sh pr <change-id> <issue> ["conventional commit title"]
    [ -n "$id" ] || usage
    issue="${3:?issue number}"
    REPO="${REPO:-$(git -C "$ROOT" remote get-url origin | sed -E 's#(git@github.com:|https://github.com/)##; s#\.git$##; s#^.*/git/##')}"
    title="${4:-feat: $(gh api "repos/$REPO/issues/$issue" --jq .title)}"
    git -C "$WT_BASE/$id" push -u origin "feature/$id"
    body="Closes #$issue

OpenSpec change: \`openspec/changes/$id\`

See the checklists in .github/pull_request_template.md and docs/scrum.md."
    url=$(gh api "repos/$REPO/pulls" -f title="$title" -f head="feature/$id" -f base=main -f body="$body" --jq .html_url)
    "$ROOT/scripts/ticket.sh" move "$issue" in-review
    echo "PR: $url"
    ;;
  merge)
    # Local fallback. Once main is protected, merge via PR.
    [ -n "$id" ] || usage
    cd "$ROOT"
    [ "$(git branch --show-current)" = "main" ] || { echo "run from main checkout"; exit 1; }
    git merge --no-ff --no-edit "feature/$id"
    if ! scripts/check.sh; then
      echo "Checks failed on merge result; reverting merge."
      git reset --hard ORIG_HEAD
      exit 1
    fi
    if [ -d "openspec/changes/$id" ]; then
      OPENSPEC_TELEMETRY=0 npx openspec archive "$id" -y
      git add -A openspec
      git commit -m "chore(openspec): archive $id"
    fi
    git push origin main
    git push origin --delete "feature/$id" 2>/dev/null || true
    git worktree remove "$WT_BASE/$id" --force || true
    git branch -d "feature/$id"
    ;;
  remove)
    [ -n "$id" ] || usage
    git -C "$ROOT" worktree remove "$WT_BASE/$id" --force
    ;;
  list) git -C "$ROOT" worktree list ;;
  *) usage ;;
esac
