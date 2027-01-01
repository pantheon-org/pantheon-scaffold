#!/usr/bin/env bash
#
# bot-pr-failure-issue.sh <gather|file|close-green|close-closed|dry-run>
#
# Keeps one Bug issue per red pull request that a bot opened (Renovate, the release App, update-pins), so a dependency or release
# pull request that goes red is recorded without anyone opening the job logs (#717). Run by .github/workflows/repo-bot-pr-failures.yml,
# one mode per job, so the job that reads log text never holds a token that can write. docs/bot-pr-failures.md describes it.
#
#   gather        reads the run (RUN_ID), its pull request and the failed jobs of its attempt, and writes a report to REPORT: the run,
#                 the pull request, each failed job and its failing step, and the error lines of its log. It writes nothing when the
#                 run belongs to no open pull request, the author is not a bot, the pull request has moved to a newer commit, no job
#                 failed (in a cancelled run, only a failed or timed out job counts: the rest were stopped by the cancel), or every failed job of a `ci` or `mutation` run is a macOS job that got no runner and retry-runnerless will
#                 re-run it (below MAX_ATTEMPTS, default 3, the same default as retry-runnerless-jobs.sh). Prints pr= and report=
#                 (base64) to GITHUB_OUTPUT.
#   file          reads only the report (REPORT, for PR_NUMBER). An open issue whose first line is the pull request's marker gets
#                 the run as a comment, once per run; a closed one is reopened, moved back to the first planned Status and gets
#                 it; otherwise a Bug is filed with Priority High, Effort Medium, Readiness Ready and the first planned Status
#                 (set-issue-fields.sh). When a run that just filed finds an older open issue for the same pull request, its own
#                 issue is closed as superseded by the older one.
#                 DRY_RUN=1 writes the issue it would file to the job summary instead.
#   close-green   for a run (RUN_ID) of a bot pull request that did not fail: when the run is on the pull request's current commit
#                 and the newest pull request run of every workflow on that commit has completed without failing, closes the
#                 pull request's open issue as completed. A cancelled run with a failed or timed out job has failed (#935).
#   close-closed  closes the open issues of every closed pull request as completed, saying whether it merged or not. It reads the pull
#                 requests named by the open issues' markers, so it needs nothing from the event that started it (#951).
#   dry-run       gather and file for a past run (RUN_ID) with DRY_RUN=1: the pull request may be closed or on another commit.
#
# Env: GH_TOKEN, GH_REPO (owner/name), DEFAULT_BRANCH (default main), and per mode the variables above. Log text is untrusted: each
#      excerpt is cut to the `##[error]` lines and the 5 lines before each, at most 40 lines a job and 8 KB in all, on line
#      boundaries, without terminal escape sequences or control characters; it sits in a fence longer than any backtick run in it,
#      and `<!--` is broken so it cannot forge a marker. gh refuses to print a log that holds escape sequences unless asked
#      (--allow-escape-sequences), so the flag is passed when the installed gh knows it; a log that cannot be read is a warning.

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"
max="${MAX_ATTEMPTS:-3}"
dry="${DRY_RUN:-}"
here="$(cd "$(dirname "$0")" && pwd)"
excerpt_lines=40
excerpt_budget=8192

usage() {
  echo "usage: bot-pr-failure-issue.sh <gather|file|close-green|close-closed|dry-run>" >&2
  exit 2
}

marker() { printf '<!-- bot-pr-failure: %s -->' "$1"; }
run_marker() { printf '<!-- bot-pr-failure-run: %s -->' "$1"; }

# code <text>: <text> as inline code, without backticks or line breaks of its own.
# shellcheck disable=SC2016 # the backticks are literal Markdown
code() { printf '`%s`' "$(printf '%s' "$1" | tr -d '`\n')"; }

# defang: breaks every `<!--`, so quoted text cannot open a comment or forge a marker.
defang() { sed 's/<!--/< !--/g'; }

# issue_with_marker <issues JSON> <pr> <jq filter on state>: the lowest issue number whose body's first line is the marker.
issue_with_marker() {
  jq -r --arg m "$(marker "$2")" "[.[] | select((.body // \"\" | split(\"\n\") | .[0]) == \$m) | $3 | .number] | min // empty" <<< "$1"
}

open_issue_for() {
  local open
  open="$(gh issue list --repo "$GH_REPO" --state open --limit 500 --json number,body)"
  issue_with_marker "$open" "$1" 'select(true)'
}

# open_issues_for <pr>: every open issue whose first line is the pull request's marker, oldest first, one number a line. Two runs that
# filed at the same moment can leave two, and a close closes them all.
open_issues_for() {
  gh issue list --repo "$GH_REPO" --state open --limit 500 --json number,body |
    jq -r --arg m "$(marker "$1")" '[.[] | select((.body // "" | split("\n") | .[0]) == $m) | .number] | sort | .[]'
}

# close_all <issues, one a line> <comment>: comments on and closes each issue as completed.
close_all() {
  local issue
  while IFS= read -r issue; do
    [ -z "$issue" ] || close_issue "$issue" "$2"
  done <<< "$1"
}

# load_run: reads the run RUN_ID into run_json, and its fields into run_name, run_sha, run_attempt, run_url.
load_run() {
  : "${RUN_ID:?RUN_ID is needed}"
  run_json="$(gh api "repos/$GH_REPO/actions/runs/$RUN_ID")"
  run_name="$(jq -r '.name' <<< "$run_json")"
  run_sha="$(jq -r '.head_sha' <<< "$run_json")"
  run_attempt="$(jq -r '.run_attempt' <<< "$run_json")"
  run_url="$(jq -r '.html_url' <<< "$run_json")"
}

# find_pr: the run's pull request, preferring the one into the default branch, else the open one whose head is the run's branch.
# A dry run also looks among closed pull requests: once a pull request closes, its old runs list none (#717). It asks for the pull
# request of the run's commit first, because a branch such as release-please's is used again and its newest one is another.
find_pr() {
  local number owner branch state=open
  [ -z "$dry" ] || state=all
  number="$(jq -r --arg base "${DEFAULT_BRANCH:-main}" \
    '([.pull_requests[]? | select(.base.ref == $base)][0].number) // (.pull_requests[0].number) // empty' <<< "$run_json")"
  if [ -z "$number" ] && [ -n "$dry" ]; then
    number="$(gh api "repos/$GH_REPO/commits/$run_sha/pulls" | jq -r '.[0].number // empty')"
  fi
  if [ -z "$number" ]; then
    owner="$(jq -r '.head_repository.owner.login // empty' <<< "$run_json")"
    branch="$(jq -r '.head_branch // empty' <<< "$run_json")"
    if [ -n "$owner" ] && [ -n "$branch" ] && [ "$branch" != "${DEFAULT_BRANCH:-main}" ]; then
      number="$(gh api "repos/$GH_REPO/pulls?head=$owner:$branch&state=$state&per_page=1" | jq -r '.[0].number // empty')"
    fi
  fi
  printf '%s' "$number"
}

# load_bot_pr: sets pr, pr_login and pr_head for the run's pull request. Fails (status 1) with the reason printed when there is none,
# it is not a bot's, or, unless dry, it is closed or has moved past the run's commit.
load_bot_pr() {
  local pr_json state
  pr="$(find_pr)"
  if [ -z "$pr" ]; then
    echo "Run $RUN_ID belongs to no open pull request; nothing to do."
    return 1
  fi
  pr_json="$(gh api "repos/$GH_REPO/pulls/$pr")"
  pr_login="$(jq -r '.user.login' <<< "$pr_json")"
  pr_head="$(jq -r '.head.sha' <<< "$pr_json")"
  state="$(jq -r '.state' <<< "$pr_json")"
  if [ "$(jq -r '.user.type' <<< "$pr_json")" != "Bot" ]; then
    echo "#$pr was opened by $pr_login, not a bot; nothing to do."
    return 1
  fi
  [ -z "$dry" ] || return 0
  if [ "$state" != "open" ]; then
    echo "#$pr is $state; nothing to do."
    return 1
  fi
  if [ "$pr_head" != "$run_sha" ]; then
    echo "Run $RUN_ID is on ${run_sha:0:7}, but #$pr is now at ${pr_head:0:7}: the run is stale; nothing to do."
    return 1
  fi
}

# excerpt <job id>: the job's error lines, with the 5 lines before each, without timestamps, at most excerpt_lines lines.
excerpt() {
  local raw log lines err esc
  if [ -z "${allow_escapes+set}" ]; then
    allow_escapes=""
    if grep -q -- '--allow-escape-sequences' <<< "$(gh api --help 2>&1)"; then allow_escapes=--allow-escape-sequences; fi
  fi
  err="$(mktemp)"
  if ! raw="$(gh api ${allow_escapes:+"$allow_escapes"} "repos/$GH_REPO/actions/jobs/$1/logs" 2> "$err")"; then
    echo "::warning::Could not read the log of job $1: $(head -c 300 "$err" | tr '\n' ' ')" >&2
    rm -f "$err"
    return 0
  fi
  rm -f "$err"
  esc="$(printf '\033')"
  log="$(sed -E -e "s/${esc}\[[0-9;]*[A-Za-z]//g" -e 's/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z //' <<< "$raw" | LC_ALL=C tr -d '\000-\010\013\014\015\016-\037\177')"
  lines="$(awk '{ buf[NR] = $0 }
    /##\[error\]/ { s = NR - 5; if (s <= last) s = last + 1; if (s < 1) s = 1; for (i = s; i <= NR; i++) print buf[i]; last = NR }' <<< "$log")"
  [ -n "$lines" ] || lines="$(tail -n 20 <<< "$log")"
  head -n "$excerpt_lines" <<< "$lines" | defang
}

# fence <text>: a backtick fence one longer than the longest backtick run in <text>, and at least three.
fence() {
  local longest
  longest="$(printf '%s' "$1" | grep -o '`\+' | awk '{ if (length > m) m = length } END { print m + 0 }')"
  [ "$longest" -ge 3 ] || longest=2
  printf '%*s' "$((longest + 1))" '' | tr ' ' '`'
}

gather() {
  local jobs failed count used=0 id name step text f
  load_run
  load_bot_pr || return 0
  jobs="$(gh api "repos/$GH_REPO/actions/runs/$RUN_ID/attempts/$run_attempt/jobs?per_page=100")"
  # In a cancelled run the cancelled jobs are the ones the cancel stopped, not failures: fail-fast left the red one as failed.
  failed="$(jq -c --arg run "$(jq -r '.conclusion // ""' <<< "$run_json")" \
    '[.jobs[] | select(.conclusion == "failure" or .conclusion == "timed_out" or (.conclusion == "cancelled" and $run != "cancelled"))][:20]' \
    <<< "$jobs")"
  count="$(jq 'length' <<< "$failed")"
  if [ "$count" -eq 0 ]; then
    echo "No job failed in attempt $run_attempt of run $RUN_ID; nothing to do."
    return 0
  fi
  case "$run_name" in
  ci | mutation | "CI: Build and test" | "CI: Mutation tests")
    if [ "$run_attempt" -lt "$max" ] &&
      jq -e 'all(.[]; (.runner_name // "") == "" and ((.labels // []) | any(test("macos"))))' <<< "$failed" > /dev/null; then
      echo "Every failed job of run $RUN_ID is a macOS job that got no runner: retry-runnerless re-runs it; nothing to do."
      return 0
    fi
    ;;
  esac
  : "${REPORT:?REPORT is needed}"
  {
    echo "[$(code "$run_name") run $RUN_ID]($run_url) failed on bot pull request #$pr ($(code "$pr_login")), commit $(code "${run_sha:0:7}"), attempt $run_attempt."
    while IFS= read -r job; do
      id="$(jq -r '.id' <<< "$job")"
      name="$(jq -r '.name' <<< "$job" | defang)"
      step="$(jq -r '[.steps[]? | select(.conclusion == "failure" or .conclusion == "timed_out")][0].name // empty' <<< "$job" | defang)"
      text="$(excerpt "$id" | LC_ALL=C awk -v budget="$((excerpt_budget - used))" '{ n += length($0) + 1; if (n > budget) exit; print }')"
      used=$((used + $(printf '%s\n' "$text" | LC_ALL=C wc -c)))
      echo ""
      echo "### $(code "$name")"
      echo ""
      if [ -n "$step" ]; then echo "Failed step: $(code "$step")"; else echo "Failed step: no step ran"; fi
      if [ -n "$text" ]; then
        f="$(fence "$text")"
        printf '\n%stext\n%s\n%s\n' "$f" "$text" "$f"
      else
        printf '\nThe job'"'"'s log could not be read; open the run.\n'
      fi
    done < <(jq -c '.[]' <<< "$failed")
  } > "$REPORT"
  gathered_pr="$pr"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    printf 'pr=%s\n' "$pr" >> "$GITHUB_OUTPUT"
    printf 'report=%s\n' "$(base64 < "$REPORT" | tr -d '\n')" >> "$GITHUB_OUTPUT"
  fi
  echo "Report written for run $RUN_ID of #$pr: $count failed job(s)."
}

# add_run <issue>: the report as a comment on <issue>, unless one of its comments already carries this run's marker.
add_run() {
  local comments body
  comments="$(gh api "repos/$GH_REPO/issues/$1/comments?per_page=100" | jq -r '.[].body')"
  if [[ "$comments" == *"$(run_marker "$RUN_ID")"* ]]; then
    echo "#$1 already has run $RUN_ID."
    return 0
  fi
  body="$(mktemp)"
  {
    cat "$REPORT"
    echo ""
    run_marker "$RUN_ID"
    echo ""
  } > "$body"
  gh issue comment "$1" --repo "$GH_REPO" --body-file "$body" < /dev/null > /dev/null
  rm -f "$body"
  echo "Added run $RUN_ID to #$1."
}

new_issue_body() {
  marker "$PR_NUMBER"
  printf '\n## What happened\n\n'
  cat "$REPORT"
  printf '\n## Consumer impact\n\nNone: a red check on a pull request a bot opened in this repository; nothing reaches consumers unless it merges.\n'
  printf '\n## Acceptance criteria\n\n'
  printf -- '- [ ] Every pull request check on #%s passes on its latest commit, or #%s is closed\n' "$PR_NUMBER" "$PR_NUMBER"
  printf -- '- [ ] The cause is fixed, or recorded in a comment here or in an issue of its own\n'
  printf '\n## Conditions of satisfaction\n\nPull request #%s is green or closed, and this issue says why it was red.\n\n' "$PR_NUMBER"
  run_marker "$RUN_ID"
  echo ""
}

file() {
  local title issues number closed body url
  : "${PR_NUMBER:?PR_NUMBER is needed}"
  : "${REPORT:?REPORT is needed}"
  : "${RUN_ID:?RUN_ID is needed}"
  title="ci: bot pull request #$PR_NUMBER is red"
  if [ -n "$dry" ]; then
    {
      echo "## Dry run: the issue this run would file"
      echo ""
      echo "Title: $title"
      echo ""
      new_issue_body
    } >> "${GITHUB_STEP_SUMMARY:-/dev/stdout}"
    echo "Dry run: wrote the issue for #$PR_NUMBER to the job summary."
    return 0
  fi
  issues="$(gh issue list --repo "$GH_REPO" --state all --limit 500 --json number,state,stateReason,body)"
  number="$(issue_with_marker "$issues" "$PR_NUMBER" 'select(.state == "OPEN")')"
  if [ -n "$number" ]; then
    add_run "$number"
    return 0
  fi
  closed="$(issue_with_marker "$issues" "$PR_NUMBER" 'select(.state == "CLOSED" and .stateReason == "COMPLETED")')"
  if [ -n "$closed" ]; then
    gh issue reopen "$closed" --repo "$GH_REPO" < /dev/null > /dev/null
    echo "Reopened #$closed: #$PR_NUMBER is red again."
    # GitHub puts a reopened issue at Backlog, which the backlog page does not rank (#1066).
    bash "$here/set-issue-fields.sh" "$closed" Status=planned
    add_run "$closed"
    return 0
  fi
  body="$(mktemp)"
  new_issue_body > "$body"
  url="$(gh issue create --repo "$GH_REPO" --type Bug --title "$title" --body-file "$body" < /dev/null)"
  number="${url##*/}"
  echo "Filed $url."
  bash "$here/set-issue-fields.sh" "$number" Priority=High Effort=Medium Readiness=Ready Status=planned
  settle "$number" "$body"
  rm -f "$body"
}

# settle <number> <body file>: when an older open issue carries the same marker (two runs filed at once), this run's issue is closed
# as superseded by it and the run is added to the older one.
settle() {
  local oldest
  oldest="$(open_issue_for "$PR_NUMBER")"
  [ -n "$oldest" ] && [ "$oldest" != "$1" ] || return 0
  add_run "$oldest"
  printf '\nSuperseded-by: #%s\n' "$oldest" >> "$2"
  gh issue edit "$1" --repo "$GH_REPO" --body-file "$2" < /dev/null > /dev/null
  gh issue close "$1" --repo "$GH_REPO" --reason "not planned" < /dev/null > /dev/null
  echo "#$1 duplicates #$oldest: closed as superseded."
}

close_issue() {
  local body
  body="$(mktemp)"
  printf '%s\n' "$2" > "$body"
  gh issue comment "$1" --repo "$GH_REPO" --body-file "$body" < /dev/null > /dev/null
  gh issue close "$1" --repo "$GH_REPO" --reason completed < /dev/null > /dev/null
  rm -f "$body"
  echo "Closed #$1."
}

# cancelled_but_red <latest runs JSON>: the names of the cancelled runs that have a failed or timed out job, comma separated. A run
# that fail-fast cancelled ends cancelled, not failure (#935). A read that fails ends the script, so no issue is closed unchecked.
cancelled_but_red() {
  local id name jobs names=""
  while IFS=$'\t' read -r id name; do
    [ -n "$id" ] || continue
    jobs="$(gh api "repos/$GH_REPO/actions/runs/$id/jobs?filter=latest&per_page=100")" || return 1
    if jq -e 'any(.jobs[]; .conclusion == "failure" or .conclusion == "timed_out")' <<< "$jobs" > /dev/null; then
      names="${names:+$names, }$name"
    fi
  done <<< "$(jq -r '.[] | select(.conclusion == "cancelled") | [.id, .name] | @tsv' <<< "$1")"
  printf '%s' "$names"
}

close_green() {
  local issues runs latest running red cancelled
  load_run
  load_bot_pr || return 0
  issues="$(open_issues_for "$pr")"
  if [ -z "$issues" ]; then
    echo "No open issue for #$pr; nothing to do."
    return 0
  fi
  runs="$(gh api "repos/$GH_REPO/actions/runs?head_sha=$run_sha&event=pull_request&per_page=100")"
  latest="$(jq -c '[.workflow_runs | group_by(.name)[] | max_by(.run_number)]' <<< "$runs")"
  running="$(jq -r '[.[] | select(.status != "completed") | .name] | join(", ")' <<< "$latest")"
  red="$(jq -r '[.[] | select(.conclusion == "failure" or .conclusion == "timed_out" or .conclusion == "startup_failure") | .name] | join(", ")' <<< "$latest")"
  if [ -n "$running" ]; then
    echo "#$pr stays tracked: $running still running on ${run_sha:0:7}."
    return 0
  fi
  cancelled="$(cancelled_but_red "$latest")"
  red="$red${red:+${cancelled:+, }}$cancelled"
  if [ -n "$red" ]; then
    echo "#$pr stays tracked: $red still red on ${run_sha:0:7}."
    return 0
  fi
  close_all "$issues" "Every pull request check of #$pr passed on commit $(code "${run_sha:0:7}") ([last run]($run_url)), so this issue is closed."
}

# close_closed: sweeps every open issue with a marker and closes those of a pull request that is closed. It takes no pull request from
# the event, so one run also picks up a close that started nothing, and no input from a pull request reaches it (#951).
close_closed() {
  local open prs pr pr_json how status=0
  open="$(gh issue list --repo "$GH_REPO" --state open --limit 500 --json number,body)"
  prs="$(jq -r '[.[] | (.body // "" | split("\n") | .[0] // "") | capture("^<!-- bot-pr-failure: (?<pr>[0-9]+) -->$") | .pr] | unique | .[]' <<< "$open")"
  while IFS= read -r pr; do
    [ -n "$pr" ] || continue
    if ! pr_json="$(gh api "repos/$GH_REPO/pulls/$pr" < /dev/null)"; then
      echo "::warning::Could not read pull request #$pr: its issue stays open."
      status=1
      continue
    fi
    [ "$(jq -r '.state' <<< "$pr_json")" = "closed" ] || continue
    how="was closed without merging"
    [ "$(jq -r '.merged_at // empty' <<< "$pr_json")" = "" ] || how="was merged"
    close_all "$(open_issues_for "$pr")" "#$pr $how."
  done <<< "$prs"
  return "$status"
}

case "${1:-}" in
gather) gather ;;
file) file ;;
close-green) close_green ;;
close-closed) close_closed ;;
dry-run)
  dry=1
  REPORT="${REPORT:-$(mktemp)}"
  gathered_pr=""
  gather
  if [ -n "$gathered_pr" ]; then PR_NUMBER="$gathered_pr" file; fi
  ;;
*) usage ;;
esac
