#!/usr/bin/env bash
# Manage feature worktrees. See docs/workflow.md and docs/adr/0002-*.
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
WT_BASE="$(dirname "$ROOT")/$(basename "$ROOT")-worktrees"
cmd="${1:-}"

# Branches are named <type>/<issue>-<change-id>, e.g. feature/40-dmx-preview
# (docs/workflow.md). CI checks the name of every PR branch.
usage() {
  echo "usage: $0 new <issue> <change-id> [type]   (type: feature, fix, docs, ci, build, chore, refactor, test, perf)"
  echo "       $0 pr <change-id> [\"conventional commit title\"]"
  echo "       $0 {merge|remove} <change-id> | list"
  exit 1
}
branch_of() { git -C "$WT_BASE/$1" branch --show-current; }

case "$cmd" in
  new)
    issue="${2:-}"; id="${3:-}"; type="${4:-feature}"
    [[ "$issue" =~ ^[0-9]+$ && "$id" =~ ^[a-z0-9]+(-[a-z0-9]+)*$ ]] || usage
    branch="$type/$issue-$id"
    mkdir -p "$WT_BASE"
    git -C "$ROOT" config core.hooksPath scripts/git-hooks   # adds "Refs: #<issue>" to commits
    # Create the branch on GitHub as a linked branch of the issue, so it shows
    # under "Development" on the issue. Falls back to a plain local branch.
    if gh issue develop "$issue" --name "$branch" --base main >/dev/null 2>&1 &&
       git -C "$ROOT" fetch -q origin "$branch"; then
      git -C "$ROOT" worktree add -b "$branch" "$WT_BASE/$id" "origin/$branch"
      git -C "$WT_BASE/$id" branch -q --set-upstream-to "origin/$branch"
    else
      echo "Could not link the branch to issue #$issue on GitHub (gh issue develop); creating it locally."
      git -C "$ROOT" worktree add -b "$branch" "$WT_BASE/$id" main
    fi
    echo "Worktree ready: $WT_BASE/$id (branch $branch)"
    ;;
  pr)
    # Push the branch and open a PR that closes the ticket (ADR-0002).
    id="${2:-}"; [ -n "$id" ] || usage
    branch="$(branch_of "$id")"
    issue="$(sed -E 's#^[a-z]+/([0-9]+)-.*#\1#' <<<"$branch")"
    [[ "$issue" =~ ^[0-9]+$ ]] || { echo "branch $branch does not follow <type>/<issue>-<change-id>"; exit 1; }
    REPO="${REPO:-$(git -C "$ROOT" remote get-url origin | sed -E 's#(git@github.com:|https://github.com/)##; s#\.git$##; s#^.*/git/##')}"
    title="${3:-feat: $(gh api "repos/$REPO/issues/$issue" --jq .title)}"
    git -C "$WT_BASE/$id" push -u origin "$branch"
    body="Closes #$issue

OpenSpec change: \`openspec/changes/$id\`

See the checklists in .github/pull_request_template.md and docs/scrum.md."
    url=$(gh api "repos/$REPO/pulls" -f title="$title" -f head="$branch" -f base=main -f body="$body" --jq .html_url)
    "$ROOT/scripts/ticket.sh" move "$issue" in-review
    echo "PR: $url"
    ;;
  merge)
    # Local fallback. Once main is protected, merge via PR.
    id="${2:-}"; [ -n "$id" ] || usage
    branch="$(branch_of "$id")"
    cd "$ROOT"
    [ "$(git branch --show-current)" = "main" ] || { echo "run from main checkout"; exit 1; }
    git merge --no-ff --no-edit "$branch"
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
    git push origin --delete "$branch" 2>/dev/null || true
    git worktree remove "$WT_BASE/$id" --force || true
    git branch -d "$branch"
    ;;
  remove)
    id="${2:-}"; [ -n "$id" ] || usage
    git -C "$ROOT" worktree remove "$WT_BASE/$id" --force
    ;;
  list) git -C "$ROOT" worktree list ;;
  *) usage ;;
esac
