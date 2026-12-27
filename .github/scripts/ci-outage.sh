#!/usr/bin/env bash
#
# ci-outage.sh
#
# Tells a run that failed because a service it downloads from failed apart from a real failure, keeps one pull request comment
# about it, and re-runs the failed jobs when a person ticks the comment's checkbox (#946, #947, ADR-0086).
#
#   classify <run id> <attempt>     prints outage, transient or other. A run is `other` unless every job that ended failure or
#                                   timed_out matches a pattern below, on the lines just before the job's first error.
#                                   `transient` is retried but not called an outage.
#   comment <head sha>              writes or updates the comment on the open pull request of that commit.
#   rerun <pr> <comment id> <user>  answers a ticked checkbox: re-runs the outage runs of the pull request's current commit.
#
# A log is untrusted input: it is only matched, never printed, copied into a comment or run. Every Actions log carries colour codes,
# which newer gh refuses to output without --allow-escape-sequences (#954), so the flag is passed where the installed gh knows it.
#
# Env: GH_REPO (owner/name), GH_TOKEN (reads runs and logs, and re-runs them), ISSUES_TOKEN (optional, reads pull requests and
#      writes comments; defaults to GH_TOKEN).

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"
issues_token="${ISSUES_TOKEN:-${GH_TOKEN:-}}"
marker='<!-- ci-outage -->'
box='Re-run the failed jobs'
bot='github-actions[bot]'
# A run is re-run by a tick only below this attempt: one automatic retry, then two ticks.
max_attempt=4
# The workflows repo-retry-runnerless.yml offers this for. None of them publishes or releases anything.
workflows='CI: Build and test
CI: Commit types
CI: Conflict markers
CI: Contract schema
CI: Features (macOS)
CI: Mutation tests
CI: No cache files
CI: OpenCode plugin
CI: Reporter Worker
CI: Shell tests
CI: Testing
PR: Issue link
PR: Title
Scan: Analysis
Scan: arbitre
Scan: cargo-deny
Scan: Secrets'

# How far above a job's first error a pattern may match, in lines.
window=30
# Each pattern is anchored to the start of the line, so the same text quoted by a test's output does not match.
outage='^mise +(WARN|ERROR) .*HTTP status server error \(50[0-4]'
outage+='|^curl: \(22\) The requested URL returned error: 50[0-4]'
outage+='|^curl: \(28\) '
outage+="|^fatal: unable to access '.*': The requested URL returned error: 50[0-4]"
outage+='|^npm (error|ERR!) code (E50[0-4]|ETIMEDOUT|ECONNRESET)'
outage+='|^##\[error\].*Response status code does not indicate success: 50[0-4]'
transient='^npm (error|ERR!) 404 Not Found - GET https://registry\.npmjs\.org/[^ ]+\.tgz'

# job_verdict <job id>: outage, transient or other for one job's log. An unreadable log is other.
job_verdict() {
  local log near err allow_escapes=""
  log="$(mktemp)"
  err="$(mktemp)"
  # The help is read whole first: with pipefail, grep -q closing the pipe early could fail the test.
  if grep -q -- '--allow-escape-sequences' <<< "$(gh api --help 2>&1)"; then allow_escapes=--allow-escape-sequences; fi
  if ! gh api ${allow_escapes:+"$allow_escapes"} "repos/$GH_REPO/actions/jobs/$1/logs" > "$log" 2> "$err"; then
    echo "::warning::Could not read the log of job $1: $(head -n 1 "$err")" >&2
    rm -f "$log" "$err"
    echo other
    return 0
  fi
  rm -f "$err"
  # Drop carriage returns, colour codes and the runner's timestamp, then keep the lines up to the first error.
  near="$(sed -e $'s/\r$//' -e $'s/\x1b\\[[0-9;]*m//g' -e 's/^[^ ]*[0-9]Z //' "$log" |
    awk -v n="$window" '{ line[NR] = $0 } /^##\[error\]/ { exit } END { for (i = (NR > n ? NR - n : 1); i <= NR; i++) print line[i] }')"
  rm -f "$log"
  if grep -qE -- "$outage" <<< "$near"; then
    echo outage
  elif grep -qE -- "$transient" <<< "$near"; then
    echo transient
  else
    echo other
  fi
}

classify() {
  local run="$1" attempt="$2" jobs job verdict=outage one
  jobs="$(gh api "repos/$GH_REPO/actions/runs/$run/attempts/$attempt/jobs?per_page=100" \
    --jq '.jobs[] | select(.conclusion == "failure" or .conclusion == "timed_out") | .id')"
  [ -n "$jobs" ] || verdict=other
  for job in $jobs; do
    one="$(job_verdict "$job")"
    case "$one" in
    other) verdict=other && break ;;
    transient) verdict=transient ;;
    esac
  done
  echo "$verdict"
}

# outage_runs <sha>: one line (id, attempt, workflow, link) for each watched workflow whose newest run of the commit is red from an
# outage after at least one retry.
outage_runs() {
  local runs id attempt name url
  runs="$(gh api "repos/$GH_REPO/actions/runs?head_sha=$1&per_page=100" --jq '.workflow_runs
    | group_by(.workflow_id) | map(max_by(.run_number)) | .[]
    | select((.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out") and .run_attempt >= 2)
    | [(.id | tostring), (.run_attempt | tostring), .name, .html_url] | join("\u001f")')"
  while IFS=$'\x1f' read -r id attempt name url; do
    [ -n "$id" ] || continue
    # The name comes from the workflow file of the commit, so only a known one is written into the comment.
    grep -qxF -- "$name" <<< "$workflows" || continue
    [ "$(classify "$id" "$attempt")" = outage ] || continue
    printf '%s\x1f%s\x1f%s\x1f%s\n' "$id" "$attempt" "$name" "$url"
  done <<< "$runs"
}

run_list() {
  local id attempt name url
  while IFS=$'\x1f' read -r id attempt name url; do
    [ -n "$id" ] || continue
    echo "- [$name]($url), attempt $attempt"
  done <<< "$1"
}

# write_comment <pr> <comment id or empty> <body>
write_comment() {
  local file
  file="$(mktemp)"
  printf '%s\n\n%s\n' "$3" "$marker" > "$file"
  if [ -n "$2" ]; then
    GH_TOKEN="$issues_token" gh api -X PATCH "repos/$GH_REPO/issues/comments/$2" -F "body=@$file" > /dev/null
  else
    GH_TOKEN="$issues_token" gh api -X POST "repos/$GH_REPO/issues/$1/comments" -F "body=@$file" > /dev/null
  fi
  rm -f "$file"
}

comment() {
  local sha="$1" pr runs id body offer="" existing
  pr="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/commits/$sha/pulls" \
    --jq "[.[] | select(.state == \"open\" and .head.sha == \"$sha\") | .number][0] // empty")"
  if [ -z "$pr" ]; then
    echo "No open pull request has $sha as its head; no outage comment."
    return 0
  fi
  runs="$(outage_runs "$sha")"
  [ -n "$runs" ] || return 0
  while IFS=$'\x1f' read -r id attempt _; do
    [ "$attempt" -ge "$max_attempt" ] || offer=1
  done <<< "$runs"
  body="**This looks like a service outage, not your change.** A download failed, and failed again when the jobs were re-run:

$(run_list "$runs")

"
  if [ -n "$offer" ]; then
    body+="- [ ] $box

Tick the box once the service is back. It needs write access to the repository."
  else
    body+="The attempts offered here are used up. Re-run the failed jobs from the run page once the service is back."
  fi
  existing="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/issues/$pr/comments?per_page=100" \
    --jq "[.[] | select(.user.login == \"$bot\" and (.body | contains(\"$marker\"))) | .id][0] // empty")"
  write_comment "$pr" "$existing" "$body"
  echo "Outage comment written on #$pr."
}

rerun() {
  local pr="$1" comment_id="$2" user="$3" permission found sha runs id attempt name url started="" result
  permission="$(gh api "repos/$GH_REPO/collaborators/$user/permission" --jq .permission)"
  case "$permission" in
  admin | write) ;;
  *)
    echo "$user may not re-run jobs here."
    return 0
    ;;
  esac
  # The comment is read again, so only the workflow's own comment on this pull request counts.
  found="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/issues/comments/$comment_id" \
    --jq '{body, author: .user.login, issue: (.issue_url | split("/") | last)}')"
  if ! jq -e --arg bot "$bot" --arg pr "$pr" --arg marker "$marker" --arg box "- [x] $box" \
    '.author == $bot and .issue == $pr and (.body | contains($marker) and contains($box))' <<< "$found" > /dev/null; then
    echo "Comment $comment_id is not a ticked outage comment of #$pr."
    return 0
  fi
  sha="$(GH_TOKEN="$issues_token" gh api "repos/$GH_REPO/pulls/$pr" --jq .head.sha)"
  runs="$(outage_runs "$sha")"
  while IFS=$'\x1f' read -r id attempt name url; do
    [ -n "$id" ] || continue
    [ "$attempt" -lt "$max_attempt" ] || continue
    if gh api -X POST "repos/$GH_REPO/actions/runs/$id/rerun-failed-jobs" > /dev/null; then
      started+="$(printf '%s\x1f%s\x1f%s\x1f%s' "$id" "$attempt" "$name" "$url")"$'\n'
    else
      echo "::warning::Could not re-run run $id."
    fi
  done <<< "$runs"
  if [ -n "$started" ]; then
    result="Re-run asked for by $user:

$(run_list "$started")

This comment changes again if the outage is still there."
  else
    result="Re-run asked for by $user, but no run of the current commit is waiting on an outage."
  fi
  write_comment "$pr" "$comment_id" "$result"
  echo "$result"
}

case "${1:-}" in
classify) classify "${2:?}" "${3:?}" ;;
comment) comment "${2:?}" ;;
rerun) rerun "${2:?}" "${3:?}" "${4:?}" ;;
*)
  echo "usage: ci-outage.sh classify <run> <attempt> | comment <sha> | rerun <pr> <comment id> <user>" >&2
  exit 2
  ;;
esac
