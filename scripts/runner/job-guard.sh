#!/usr/bin/env bash
# Job-started hook for the self-hosted Mac runner (docs/self-hosted-runner.md).
# The runner runs it before every job; a non-zero exit fails the job before
# any workflow code runs. It lives outside the repository checkout, so a pull
# request cannot change it: only pushes and pull requests from branches of
# this repository (people with write access) may run on the Mac.
set -euo pipefail

allowed_repo="${AI_DISCO_REPO:-philippsimon/ai-disco}"

deny() {
  echo "::error::Self-hosted runner refused this job: $1"
  exit 1
}

[ "${GITHUB_REPOSITORY:-}" = "$allowed_repo" ] || deny "repository ${GITHUB_REPOSITORY:-unknown}"

case "${GITHUB_EVENT_NAME:-}" in
  push | workflow_dispatch) ;;
  pull_request)
    command -v jq >/dev/null || deny "jq is not installed on the runner"
    head_repo=$(jq -r '.pull_request.head.repo.full_name // ""' "$GITHUB_EVENT_PATH")
    [ "$head_repo" = "$allowed_repo" ] || deny "pull request from fork ${head_repo:-unknown}"
    ;;
  *) deny "event ${GITHUB_EVENT_NAME:-unknown}" ;;
esac

echo "Self-hosted runner guard: ${GITHUB_EVENT_NAME} on ${GITHUB_REPOSITORY} allowed."
