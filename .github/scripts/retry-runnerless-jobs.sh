#!/usr/bin/env bash
#
# retry-runnerless-jobs.sh
#
# Re-runs once the failed jobs of a finished run that a service outage failed (ci-outage.sh says which), and comments on the pull
# request when the outage stays (#945).
#
# Also re-runs the failed jobs of a finished `ci`, `mutation`, `release` or `features-macos` run when every one of them is a macOS job that never got a runner: GitHub
# sometimes cancels the `macos-latest` job of a pull request after it waited for a machine that never came, and the red check says nothing
# about the change. Run by .github/workflows/repo-retry-runnerless.yml when a run of a workflow it watches completes without success.
#
# When a `ci` run on a release-please branch ends red and is not retried, one comment on the release pull request names the run, the
# failed jobs and what to do (#739). When a run on `main` ends red after retries (or with a real failure that cannot be retried), one Bug issue is filed, naming the run and
# every failed job (#523), with Priority `Urgent`, Effort `Medium`, Readiness `Ready` and the first planned Status set by set-issue-fields.sh
# (#717, #866). Open and closed issues are listed for the marker `<!-- ci-failure: RUN_ID -->`, so a retry, a manual re-run or a repeated workflow_run never
# files the same run twice. A `ci` run gets an issue of its own. Any other workflow (the nightly `mutation`
# run, #591) adds a comment to its open `<workflow>: main run ... is red` issue when there is one, so a run that stays red night after night
# keeps one issue rather than filing one a night.
#
# A `release` run is a tag push, so its branch is the tag. When one ends red and is not retried, one Bug issue says what was published:
# nothing, a pre-release, or a release that is or is not marked Latest (#843). A dry run started by hand is on a branch and files nothing.
#
# Env: GH_TOKEN (a token that may re-run workflows and read the runs), GH_REPO (owner/name), RUN_ID, RUN_ATTEMPT (the run that finished),
#      HEAD_BRANCH (its branch), HEAD_SHA (its commit, for the outage comment), OUTAGE_SCRIPT (default ci-outage.sh beside this one), RUN_URL (the run's link, for the issue), MAX_ATTEMPTS (default 3, so at most two retries),
#      ISSUES_TOKEN (optional token that may read and write issues; defaults to GH_TOKEN),
#      WORKFLOW_NAME (the workflow's `name:`, or its short name; default `ci`), WORKFLOW_ID (its id or file name; default `ci.yml`).
#      PRIORITY_FIELD_ID, EFFORT_FIELD_ID, READINESS_FIELD_ID (the organisation's numeric issue-field ids; a missing one leaves that field unset).
#
#   - no failed job: say so and stop.
#   - a newer run of the same workflow on the same branch: the run was replaced (a new push), so it is left alone.
#   - attempt 1 with every broken job on an outage or a transient error: POST rerun-failed-jobs (not for `release`).
#   - any other failed job that ran on a runner, or that is not a macOS job: a real failure, never retried.
#   - the run is at its last attempt: a warning, and the run stays red.
#   - otherwise: POST rerun-failed-jobs, which re-runs the failed jobs and the jobs that depend on them.
#   - on `main`, when the run ends red (a real failure, or the last attempt still runnerless): file one issue for the run, or for a
#     workflow other than `ci`, comment on its open issue.

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"
: "${RUN_ID:?RUN_ID is needed}"
: "${RUN_ATTEMPT:?RUN_ATTEMPT is needed}"
: "${HEAD_BRANCH:?HEAD_BRANCH is needed}"
max="${MAX_ATTEMPTS:-3}"
issues_token="${ISSUES_TOKEN:-$GH_TOKEN}"
workflow="${WORKFLOW_NAME:-ci}"
workflow_id="${WORKFLOW_ID:-ci.yml}"
# The event carries the workflow's `name:` (ADR-0084). The rules below, and the issue titles already filed, use the short name.
case "$workflow" in
"CI: Build and test") workflow=ci ;;
"CI: Mutation tests") workflow=mutation ;;
"CI: Features (macOS)") workflow=features-macos ;;
"Release: Publish") workflow=release ;;
esac

# One line per job that did not pass: name, runner name (empty when no runner took it), runner labels, number of steps, conclusion.
# The fields are joined with the unit separator, not a tab: read collapses a run of tabs, so an empty runner name would vanish.
failed="$(gh api "repos/$GH_REPO/actions/runs/$RUN_ID/attempts/$RUN_ATTEMPT/jobs?per_page=100" --jq '.jobs[]
  | select(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out")
  | [.name, (.runner_name // ""), (.labels | join(",")), (.steps | length | tostring), .conclusion] | join("\u001f")')"

if [ -z "$failed" ]; then
  echo "No job failed in attempt $RUN_ATTEMPT of run $RUN_ID."
  exit 0
fi

latest="$(gh api "repos/$GH_REPO/actions/workflows/$workflow_id/runs?branch=$HEAD_BRANCH&per_page=1" --jq '.workflow_runs[0].id')"
if [ "$latest" != "$RUN_ID" ]; then
  echo "Not retrying: run $latest replaced run $RUN_ID on $HEAD_BRANCH."
  exit 0
fi

# A job that ended failure or timed_out broke the run; the cancelled ones beside it were stopped by fail-fast and are not named
# (#936). With none, the cancelled jobs are what is wrong, as when a macOS job never got a runner.
broke="$(printf '%s\n' "$failed" | awk -F '\037' '$5 == "failure" || $5 == "timed_out"')"

names=()
retry_block=""
while IFS=$'\x1f' read -r name runner labels steps _; do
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
done < <(printf '%s\n' "${broke:-$failed}")

# run_summary: the run's link and its failed jobs, as Markdown lines for an issue body or a comment.
run_summary() {
  echo "[$workflow run $RUN_ID](${RUN_URL:-https://github.com/$GH_REPO/actions/runs/$RUN_ID}) on \`$HEAD_BRANCH\` finished red at attempt $RUN_ATTEMPT."
  echo ""
  echo "Failed jobs:"
  echo ""
  for name in "${names[@]}"; do
    echo "- \`$name\`"
  done
}

# open_workflow_issue: prints the number of the oldest open "<workflow>: main run ... is red" issue, or nothing when none is open.
open_workflow_issue() {
  local open
  if ! open="$(GH_TOKEN="$issues_token" gh issue list --repo "$GH_REPO" --state open --limit 500 \
    --json number,title 2> /dev/null)"; then
    echo "::warning::Could not list the open issues; nothing filed for run $RUN_ID." >&2
    return 1
  fi
  jq -r --arg p "$workflow: main run " '[ .[] | select(.title | startswith($p)) | .number ] | min // empty' <<< "$open"
}

# comment_on_open_issue <number> <marker>: adds the run to the open issue, unless one of its comments already carries the run's marker.
comment_on_open_issue() {
  local number="$1" marker="$2" comments body
  if ! comments="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/issues/$number/comments?per_page=100" --jq '.[].body' 2> /dev/null)"; then
    echo "::warning::Could not read the comments of issue #$number; nothing added for run $RUN_ID."
    return 1
  fi
  if [[ "$comments" == *"$marker"* ]]; then
    echo "Issue #$number already tracks run $RUN_ID."
    return 0
  fi
  body="$(mktemp)"
  {
    run_summary
    echo ""
    echo "$marker"
  } > "$body"
  if GH_TOKEN="$issues_token" gh issue comment "$number" --repo "$GH_REPO" --body-file "$body" < /dev/null > /dev/null; then
    echo "Added run $RUN_ID to issue #$number."
  else
    rm -f "$body"
    echo "::warning::Could not add run $RUN_ID to issue #$number."
    return 1
  fi
  rm -f "$body"
}

# file_main_failure_issue: files one Bug issue for the red run on main, unless an issue with its marker already exists. For a workflow
# other than ci, an open issue of that workflow gets a comment instead.
file_main_failure_issue() {
  local marker="<!-- ci-failure: $RUN_ID -->" existing body
  existing="$(issue_for_marker "$marker")" || return 1
  if [ -n "$existing" ]; then
    echo "Issue #$existing already tracks run $RUN_ID."
    return 0
  fi
  if [ "$workflow" != "ci" ]; then
    open="$(open_workflow_issue)" || return 1
    if [ -n "$open" ]; then
      comment_on_open_issue "$open" "$marker"
      return
    fi
  fi

  body="$(mktemp)"
  {
    echo "## What happened"
    echo ""
    run_summary
    echo ""
    echo "## Consumer impact"
    echo ""
    echo "None: repository-internal CI of this repository."
    echo ""
    echo "## Acceptance criteria"
    echo ""
    echo "- [ ] \`$workflow\` on \`main\` has no failing job for this commit"
    echo "- [ ] the next \`$workflow\` run on \`main\` is green"
    echo ""
    echo "## Conditions of satisfaction"
    echo ""
    if [ "$workflow" = "ci" ]; then
      echo "\`ci\` on \`main\` is green again and run $RUN_ID no longer blocks a release."
    else
      echo "\`$workflow\` on \`main\` is green again."
    fi
    echo ""
    echo "$marker"
  } > "$body"

  create_bug_issue "$workflow: main run $RUN_ID is red" "$body"
}

# issue_for_marker <marker>: prints the number of the issue, open or closed, that carries the marker, or nothing.
issue_for_marker() {
  local issues
  if ! issues="$(GH_TOKEN="$issues_token" gh issue list --repo "$GH_REPO" --state all --limit 500 \
    --json number,body 2> /dev/null)"; then
    echo "::warning::Could not list the issues; no issue filed for run $RUN_ID." >&2
    return 1
  fi
  jq -r --arg m "$1" '[ .[] | select((.body // "") | contains($m)) | .number ] | min // empty' <<< "$issues"
}

# create_bug_issue <title> <body file>: files the Bug issue, sets its fields and removes the body file.
create_bug_issue() {
  local title="$1" body="$2" url
  if url="$(GH_TOKEN="$issues_token" gh issue create --repo "$GH_REPO" --type Bug \
    --title "$title" --body-file "$body" < /dev/null)"; then
    echo "Filed issue ${url}."
    GH_TOKEN="$issues_token" bash "$(dirname "$0")/set-issue-fields.sh" "${url##*/}" Priority=Urgent Effort=Medium Readiness=Ready Status=planned
  else
    rm -f "$body"
    echo "::warning::Could not file an issue for run $RUN_ID."
    return 1
  fi
  rm -f "$body"
}

# release_state: one sentence saying how far the release of the tag got. A draft cannot be read with contents: read, so a tag
# with no readable release is one that was not published.
release_state() {
  local prerelease latest
  if ! prerelease="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/releases/tags/$HEAD_BRANCH" --jq .prerelease 2>&1)"; then
    if [[ "$prerelease" == *"HTTP 404"* ]]; then
      echo "$HEAD_BRANCH is not published: it is still a draft, or has no release."
    else
      echo "The release of $HEAD_BRANCH could not be read; check the Releases page."
    fi
  elif [ "$prerelease" = true ]; then
    echo "$HEAD_BRANCH is published as a pre-release and not marked Latest."
  elif latest="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/releases/latest" --jq .tag_name 2> /dev/null)" && [ "$latest" = "$HEAD_BRANCH" ]; then
    echo "$HEAD_BRANCH is published and marked Latest."
  else
    echo "$HEAD_BRANCH is published, but not marked Latest."
  fi
}

# file_release_failure_issue: files one Bug issue for a red release run of a tag, saying what was and was not published (#843).
file_release_failure_issue() {
  local marker="<!-- ci-failure: $RUN_ID -->" existing body
  [ "$workflow" = "release" ] || return 0
  case "$HEAD_BRANCH" in v[0-9]*) ;; *) return 0 ;; esac
  existing="$(issue_for_marker "$marker")" || return 1
  if [ -n "$existing" ]; then
    echo "Issue #$existing already tracks run $RUN_ID."
    return 0
  fi
  body="$(mktemp)"
  {
    echo "## What happened"
    echo ""
    run_summary
    echo ""
    release_state
    echo ""
    echo "What to do: docs/release-process.md says how to recover, by the job that failed."
    echo ""
    echo "## Consumer impact"
    echo ""
    echo "None: repository-internal CI of this repository."
    echo ""
    echo "## Acceptance criteria"
    echo ""
    echo "- [ ] the release run of \`$HEAD_BRANCH\` is green"
    echo "- [ ] \`$HEAD_BRANCH\` is published and promoted, or a later version replaces it"
    echo ""
    echo "## Conditions of satisfaction"
    echo ""
    echo "The release of \`$HEAD_BRANCH\` is no longer part way."
    echo ""
    echo "$marker"
  } > "$body"
  create_bug_issue "release: $HEAD_BRANCH run $RUN_ID is red" "$body"
}

# report_red_run <reason>: says that the run stays red, where the workflow and the branch ask for it.
report_red_run() {
  if [ "$workflow" = "release" ]; then
    file_release_failure_issue || return 1
    return 0
  fi
  if [ "$HEAD_BRANCH" = "main" ]; then
    file_main_failure_issue || return 1
  fi
  comment_on_release_pr "$1"
}

# comment_on_release_pr <reason>: a red `ci` run on a release-please branch says so on the open release pull request, once per run (the run's
# marker is looked up in the PR's comments). A release pull request that is red with nobody told is what #739 closes.
comment_on_release_pr() {
  local reason="$1" pr marker="<!-- ci-failure: $RUN_ID -->" comments body err
  case "$HEAD_BRANCH" in release-please--*) ;; *) return 0 ;; esac
  [ "$workflow" = "ci" ] || return 0
  if ! pr="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/pulls?head=${GH_REPO%%/*}:$HEAD_BRANCH&state=open&per_page=1" --jq '.[0].number // empty' 2> /dev/null)" || [ -z "$pr" ]; then
    echo "::warning::Could not find the open release pull request for $HEAD_BRANCH; nothing commented for run $RUN_ID."
    return 1
  fi
  if ! comments="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/issues/$pr/comments?per_page=100" --jq '.[].body' 2> /dev/null)"; then
    echo "::warning::Could not read the comments of #$pr; nothing added for run $RUN_ID."
    return 1
  fi
  if [[ "$comments" == *"$marker"* ]]; then
    echo "#$pr already carries the comment for run $RUN_ID."
    return 0
  fi
  body="$(mktemp)"
  {
    echo "**This release pull request is red, and it will not merge until \`ci\` is green.**"
    echo ""
    run_summary
    echo ""
    echo "Why it was not fixed by itself: $reason"
    echo ""
    echo "What to do: open the run and read the failed jobs. If a macOS job never got a runner, re-run the failed jobs from the run page (Re-run failed jobs); the automatic retry stops at attempt $max. If a job ran and failed, fix the cause on \`main\` and let release-please update this pull request."
    echo ""
    echo "$marker"
  } > "$body"
  # REST, not `gh issue comment`: that looks the pull request up through GraphQL, which the job's issues: write token cannot read (#746).
  if err="$(GH_TOKEN="$issues_token" gh api -X POST "repos/$GH_REPO/issues/$pr/comments" -F "body=@$body" < /dev/null 2>&1 > /dev/null)"; then
    echo "Commented on release pull request #$pr for run $RUN_ID."
  else
    rm -f "$body"
    echo "::warning::Could not comment on #$pr for run $RUN_ID: $err"
    return 1
  fi
  rm -f "$body"
}

# A failure from a service outage is re-run once; one that stays is said on the pull request, with a checkbox to re-run it (#946,
# #947). A release run writes to shared places, so it is never re-run for this.
outage_script="${OUTAGE_SCRIPT:-$(dirname "$0")/ci-outage.sh}"
if [ -n "$broke" ] && [ "$workflow" != "release" ]; then
  verdict="$(bash "$outage_script" classify "$RUN_ID" "$RUN_ATTEMPT")"
  if [ "$verdict" != other ] && [ "$RUN_ATTEMPT" -eq 1 ]; then
    echo "Re-running the failed jobs of run $RUN_ID once: its failures look like a passing fault ($verdict)."
    gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/rerun-failed-jobs"
    {
      echo "### Retried run $RUN_ID"
      for n in "${names[@]}"; do echo "- $n: $verdict in attempt $RUN_ATTEMPT"; done
    } >> "$GITHUB_STEP_SUMMARY"
    exit 0
  fi
  if [ "$verdict" = outage ]; then
    bash "$outage_script" comment "${HEAD_SHA:?}" || exit 1
    # The outage comment says more than the red release pull request comment would.
    case "$HEAD_BRANCH" in release-please--*) exit 0 ;; esac
  fi
fi

# Only these workflows report a red run; the other ones are watched for outages alone.
case "$workflow" in
ci | mutation | features-macos | release) ;;
*)
  echo "Not retrying: ${retry_block:-$workflow is watched for outages only.}"
  exit 0
  ;;
esac

if [ -n "$retry_block" ]; then
  echo "Not retrying: $retry_block"
  report_red_run "$retry_block" || exit 1
  exit 0
fi

if [ "$RUN_ATTEMPT" -ge "$max" ]; then
  echo "::warning title=No macOS runner::Run $RUN_ID still had no macOS runner after $RUN_ATTEMPT attempts: ${names[*]}. Re-run it by hand."
  report_red_run "no macOS runner was available after $RUN_ATTEMPT attempts." || exit 1
  exit 0
fi

echo "Re-running the failed jobs of run $RUN_ID (attempt $RUN_ATTEMPT of $max): ${names[*]}"
gh api -X POST "repos/$GH_REPO/actions/runs/$RUN_ID/rerun-failed-jobs"
{
  echo "### Retried run $RUN_ID"
  for n in "${names[@]}"; do echo "- $n: no runner in attempt $RUN_ATTEMPT"; done
} >> "$GITHUB_STEP_SUMMARY"
