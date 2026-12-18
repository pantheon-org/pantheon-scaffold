#!/usr/bin/env bash
#
# retry-runnerless-jobs.sh
#
# Re-runs the failed jobs of a finished `ci` run when every one of them is a macOS job that never got a runner: GitHub sometimes cancels
# the `macos-latest` job of a pull request after it waited for a machine that never came, and the red check says nothing about the
# change. Run by .github/workflows/retry-runnerless.yml when a `ci` run completes without success.
#
# When a `ci` run on `main` ends red after retries (or with a real failure that cannot be retried), one Bug issue is filed, naming the run and
# every failed job (#523). Open and closed issues are listed for the marker `<!-- ci-failure: RUN_ID -->`, so a retry, a manual re-run or a
# repeated workflow_run never files the same run twice.
#
# Env: GH_TOKEN (a token that may re-run workflows and read the runs), GH_REPO (owner/name), RUN_ID, RUN_ATTEMPT (the run that finished),
#      HEAD_BRANCH (its branch), RUN_URL (the run's link, for the issue), MAX_ATTEMPTS (default 3, so at most two retries),
#      ISSUES_TOKEN (optional token that may read and write issues; defaults to GH_TOKEN).
#
#   - no failed job: say so and stop.
#   - a newer `ci` run on the same branch: the run was replaced (a new push), so it is left alone.
#   - any failed job that ran on a runner, or that is not a macOS job: a real failure, never retried.
#   - the run is at its last attempt: a warning, and the run stays red.
#   - otherwise: POST rerun-failed-jobs, which re-runs the failed jobs and the jobs that depend on them.
#   - on `main`, when the run ends red (a real failure, or the last attempt still runnerless): file one issue for the run.

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"
: "${RUN_ID:?RUN_ID is needed}"
: "${RUN_ATTEMPT:?RUN_ATTEMPT is needed}"
: "${HEAD_BRANCH:?HEAD_BRANCH is needed}"
max="${MAX_ATTEMPTS:-3}"
issues_token="${ISSUES_TOKEN:-$GH_TOKEN}"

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
retry_block=""
while IFS=$'\x1f' read -r name runner labels steps; do
  [ -n "$name" ] || continue
  names+=("$name")
  if [ -z "$retry_block" ]; then
    if [ -n "$runner" ] || [ "$steps" != 0 ]; then
      retry_block="$name ran on a runner and failed."
    else
      case ",$labels," in
      *,macos*) ;;
      *) retry_block="$name is not a macOS job." ;;
      esac
    fi
  fi
done < <(printf '%s\n' "$failed")

# file_main_failure_issue: files one Bug issue for the red run on main, unless an issue with its marker already exists.
file_main_failure_issue() {
  local marker="<!-- ci-failure: $RUN_ID -->" issues existing body url
  if ! issues="$(GH_TOKEN="$issues_token" gh issue list --repo "$GH_REPO" --state all --limit 500 \
    --json number,body 2> /dev/null)"; then
    echo "::warning::Could not list the issues; no issue filed for run $RUN_ID."
    return 1
  fi
  existing="$(jq -r --arg m "$marker" '
    [ .[] | select((.body // "") | contains($m)) | .number ] | min // empty
  ' <<< "$issues")"
  if [ -n "$existing" ]; then
    echo "Issue #$existing already tracks run $RUN_ID."
    return 0
  fi

  body="$(mktemp)"
  {
    echo "## What happened"
    echo ""
    echo "[ci run $RUN_ID](${RUN_URL:-https://github.com/$GH_REPO/actions/runs/$RUN_ID}) on \`main\` finished red at attempt $RUN_ATTEMPT."
    echo ""
    echo "Failed jobs:"
    echo ""
    for name in "${names[@]}"; do
      echo "- \`$name\`"
    done
    echo ""
    echo "## Consumer impact"
    echo ""
    echo "None: repository-internal CI of this repository."
    echo ""
    echo "## Acceptance criteria"
    echo ""
    echo "- [ ] \`ci\` on \`main\` has no failing job for this commit"
    echo "- [ ] the next \`ci\` run on \`main\` is green"
    echo ""
    echo "## Conditions of satisfaction"
    echo ""
    echo "\`ci\` on \`main\` is green again and run $RUN_ID no longer blocks a release."
    echo ""
    echo "$marker"
  } > "$body"

  if url="$(GH_TOKEN="$issues_token" gh issue create --repo "$GH_REPO" --type Bug \
    --title "ci: main run $RUN_ID is red" --body-file "$body" < /dev/null)"; then
    echo "Filed issue ${url}."
  else
    rm -f "$body"
    echo "::warning::Could not file an issue for run $RUN_ID."
    return 1
  fi
  rm -f "$body"
}

if [ -n "$retry_block" ]; then
  echo "Not retrying: $retry_block"
  if [ "$HEAD_BRANCH" = "main" ]; then
    file_main_failure_issue || exit 1
  fi
  exit 0
fi

if [ "$RUN_ATTEMPT" -ge "$max" ]; then
  echo "::warning title=No macOS runner::Run $RUN_ID still had no macOS runner after $RUN_ATTEMPT attempts: ${names[*]}. Re-run it by hand."
  if [ "$HEAD_BRANCH" = "main" ]; then
    file_main_failure_issue || exit 1
  fi
  exit 0
fi

echo "Re-running the failed jobs of run $RUN_ID (attempt $RUN_ATTEMPT of $max): ${names[*]}"
gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/rerun-failed-jobs"
{
  echo "### Retried run $RUN_ID"
  for n in "${names[@]}"; do echo "- $n: no runner in attempt $RUN_ATTEMPT"; done
} >> "$GITHUB_STEP_SUMMARY"
