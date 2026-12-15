#!/usr/bin/env bash
#
# retry-runnerless-jobs.sh
#
# Re-runs the failed jobs of a finished `ci` run when every one of them is a macOS job that never got a runner: GitHub sometimes cancels
# the `macos-latest` job of a pull request after it waited for a machine that never came, and the red check says nothing about the
# change. Run by .github/workflows/retry-runnerless.yml when a `ci` run completes without success.
#
# Env: GH_TOKEN (a token that may re-run workflows), GH_REPO (owner/name), RUN_ID, RUN_ATTEMPT (the run that finished),
#      HEAD_BRANCH (its branch), MAX_ATTEMPTS (default 3, so at most two retries).
#
#   - no failed job: say so and stop.
#   - a newer `ci` run on the same branch: the run was replaced (a new push), so it is left alone.
#   - any failed job that ran on a runner, or that is not a macOS job: a real failure, never retried.
#   - the run is at its last attempt: a warning, and the run stays red.
#   - otherwise: POST rerun-failed-jobs, which re-runs the failed jobs and the jobs that depend on them.

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"
: "${RUN_ID:?RUN_ID is needed}"
: "${RUN_ATTEMPT:?RUN_ATTEMPT is needed}"
: "${HEAD_BRANCH:?HEAD_BRANCH is needed}"
max="${MAX_ATTEMPTS:-3}"

# One line per failed job: name, runner name (empty when no runner took it), runner labels, number of steps. The fields are joined
# with the unit separator, not a tab: read collapses a run of tabs, so an empty runner name would vanish.
failed="$(gh api "repos/$GH_REPO/actions/runs/$RUN_ID/attempts/$RUN_ATTEMPT/jobs?per_page=100" --jq '.jobs[]
  | select(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out")
  | [.name, (.runner_name // ""), (.labels | join(",")), (.steps | length | tostring)] | join("\u001f")')"

if [ -z "$failed" ]; then
  echo "No job failed in attempt $RUN_ATTEMPT of run $RUN_ID."
  exit 0
fi

latest="$(gh api "repos/$GH_REPO/actions/workflows/ci.yml/runs?branch=$HEAD_BRANCH&per_page=1" --jq '.workflow_runs[0].id')"
if [ "$latest" != "$RUN_ID" ]; then
  echo "Not retrying: run $latest replaced run $RUN_ID on $HEAD_BRANCH."
  exit 0
fi

names=()
while IFS=$'\x1f' read -r name runner labels steps; do
  [ -n "$name" ] || continue
  if [ -n "$runner" ] || [ "$steps" != 0 ]; then
    echo "Not retrying: $name ran on a runner and failed."
    exit 0
  fi
  case ",$labels," in
  *,macos*) ;;
  *)
    echo "Not retrying: $name is not a macOS job."
    exit 0
    ;;
  esac
  names+=("$name")
done < <(printf '%s\n' "$failed")

if [ "$RUN_ATTEMPT" -ge "$max" ]; then
  echo "::warning title=No macOS runner::Run $RUN_ID still had no macOS runner after $RUN_ATTEMPT attempts: ${names[*]}. Re-run it by hand."
  exit 0
fi

echo "Re-running the failed jobs of run $RUN_ID (attempt $RUN_ATTEMPT of $max): ${names[*]}"
gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/rerun-failed-jobs"
{
  echo "### Retried run $RUN_ID"
  for n in "${names[@]}"; do echo "- $n: no runner in attempt $RUN_ATTEMPT"; done
} >> "$GITHUB_STEP_SUMMARY"
