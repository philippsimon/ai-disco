#!/usr/bin/env bash
# Backlog helper over the GitHub REST API (agents cannot use GraphQL).
# Labels are the source of truth for the board (ADR-0002, docs/scrum.md).
#
#   scripts/ticket.sh next                 Ready + unblocked tickets, by priority
#   scripts/ticket.sh board                all open tickets grouped by status
#   scripts/ticket.sh move <n> <status>    backlog|ready|in-progress|in-review
#   scripts/ticket.sh block <n> <blocker>  record "<n> is blocked by <blocker>"
#   scripts/ticket.sh wip                  count of tickets in progress (limit 4)
set -euo pipefail

REPO="${REPO:-$(git remote get-url origin | sed -E 's#(git@github.com:|https://github.com/)##; s#\.git$##; s#^.*/git/##')}"
WIP_LIMIT=4
STATUSES="backlog ready in-progress in-review"
cmd="${1:-}"

open_issues() {
  local page=1
  while :; do
    local out
    out=$(gh api "repos/$REPO/issues?state=open&per_page=100&page=$page" \
      --jq '.[] | select(.pull_request == null) | [.number, ([.labels[].name | select(startswith("priority:"))][0] // "priority:P9"), ([.labels[].name | select(startswith("status:"))][0] // "status:backlog"), .title] | @tsv')
    [ -n "$out" ] || break
    echo "$out"; page=$((page + 1))
  done
}

open_blockers() {
  gh api "repos/$REPO/issues/$1/dependencies/blocked_by" --jq '[.[] | select(.state == "open") | .number] | join(",")' 2>/dev/null || echo ""
}

case "$cmd" in
  next)
    open_issues | awk -F'\t' '$3 == "status:ready" || $3 == "status:backlog"' | sort -t$'\t' -k2,2 -k1,1n |
      while IFS=$'\t' read -r n prio status title; do
        b=$(open_blockers "$n")
        if [ -z "$b" ]; then printf '#%s\t%s\t%s\t%s\n' "$n" "${prio#priority:}" "${status#status:}" "$title"; fi
      done
    ;;
  board)
    issues=$(open_issues)
    for s in $STATUSES; do
      echo "== $s"
      echo "$issues" | awk -F'\t' -v s="status:$s" '$3 == s {printf "  #%s %s %s\n", $1, substr($2, 10), $4}' | sort -k2,2
    done
    ;;
  move)
    n="${2:?issue}"; to="${3:?status}"
    echo " $STATUSES " | grep -q " $to " || { echo "status must be one of: $STATUSES"; exit 1; }
    if [ "$to" = "in-progress" ]; then
      wip=$(open_issues | awk -F'\t' '$3 == "status:in-progress"' | wc -l)
      [ "$wip" -lt "$WIP_LIMIT" ] || { echo "WIP limit $WIP_LIMIT reached"; exit 1; }
      b=$(open_blockers "$n"); [ -z "$b" ] || { echo "#$n is blocked by open #$b"; exit 1; }
    fi
    for s in $STATUSES; do
      gh api -X DELETE "repos/$REPO/issues/$n/labels/status:$s" >/dev/null 2>&1 || true
    done
    gh api "repos/$REPO/issues/$n/labels" -f "labels[]=status:$to" >/dev/null
    echo "#$n -> $to"
    ;;
  block)
    n="${2:?issue}"; blocker="${3:?blocking issue}"
    id=$(gh api "repos/$REPO/issues/$blocker" --jq .id)
    gh api "repos/$REPO/issues/$n/dependencies/blocked_by" -F "issue_id=$id" >/dev/null
    echo "#$n blocked by #$blocker"
    ;;
  wip)
    open_issues | awk -F'\t' '$3 == "status:in-progress"' | wc -l
    ;;
  *)
    sed -n '2,10p' "$0"; exit 1
    ;;
esac
