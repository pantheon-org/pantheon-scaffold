#!/usr/bin/env bats
# shellcheck disable=SC2016

bats_require_minimum_version 1.5.0

setup() {
  load test_helper
  common_setup
  export ISSUES_TOKEN=issues-token
  # FAILED: the ids of the failed jobs. LOG_<id>: that job's log. RUNS: the runs of the commit. COMMENT_ID: the outage comment's id.
  # PERMISSION: the ticker's permission. BODY: the ticked comment's body. AUTHOR: its author.
  export FAILED=11 LOG_11="" LOG_12="" COMMENT_ID="" PERMISSION=write AUTHOR="github-actions[bot]"
  export BODY=$'- [x] Re-run the failed jobs\n<!-- ci-outage -->'
  export RUNS=$'9\x1f2\x1fCI: Testing\x1fhttps://github.com/owner/name/actions/runs/9\n'
  # ESCAPES: this gh refuses a log with escape sequences unless told otherwise. NO_LOG: the log cannot be read.
  export ESCAPES="" NO_LOG=""
  stub gh '
if [ "$*" = "api --help" ]; then [ -z "$ESCAPES" ] || echo "  --allow-escape-sequences"; exit 0; fi
case "$*" in *"/logs")
  [ -z "$NO_LOG" ] || { echo "HTTP 404" >&2; exit 1; }
  if [ -n "$ESCAPES" ]; then
    [ "$2" = --allow-escape-sequences ] || { echo "refusing to output escape sequences" >&2; exit 1; }
    set -- api "$3"
  fi ;;
esac
case "$*" in
  "api repos/owner/name/actions/runs/"*"/attempts/"*"/jobs?per_page=100 --jq "*) [ -z "$FAILED" ] || printf "%s\n" $FAILED ;;
  "api repos/owner/name/actions/jobs/11/logs") printf "%s\n" "$LOG_11" ;;
  "api repos/owner/name/actions/jobs/12/logs") printf "%s\n" "$LOG_12" ;;
  "api repos/owner/name/commits/abc/pulls --jq "*) echo "${PR-55}" ;;
  "api repos/owner/name/actions/runs?head_sha=abc&per_page=100 --jq "*) printf "%s" "$RUNS" ;;
  "api repos/owner/name/issues/55/comments?per_page=100 --jq "*) printf "%s" "$COMMENT_ID" ;;
  "api -X POST repos/owner/name/issues/55/comments -F body=@"*|"api -X PATCH repos/owner/name/issues/comments/"*" -F body=@"*)
    for a in "$@"; do case "$a" in body=@*) cp "${a#body=@}" "$STUB_DIR/body.md" ;; esac; done ;;
  "api repos/owner/name/collaborators/ann/permission --jq .permission") echo "$PERMISSION" ;;
  "api repos/owner/name/issues/comments/5 --jq "*) jq -n --arg b "$BODY" --arg a "$AUTHOR" "{body:\$b,author:\$a,issue:\"55\"}" ;;
  "api repos/owner/name/pulls/55 --jq .head.sha") echo abc ;;
  "api -X POST repos/owner/name/actions/runs/9/rerun-failed-jobs") ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

ts='2026-12-26T19:24:46.3342452Z '
mise_503="${ts}"$'\e[33mmise\e[0m \e[33mWARN\e[0m  HTTP GET https://raw.githubusercontent.com/x failed: HTTP status server error (503 Service Unavailable) for url (https://x)\n'"${ts}##[error]Process completed with exit code 1."
npm_404="${ts}npm error 404 Not Found - GET https://registry.npmjs.org/a/-/a-1.0.0.tgz - Not found"$'\n'"${ts}##[error]Process completed with exit code 1."
assertion="${ts}assertion failed: left == right"$'\n'"${ts}##[error]Process completed with exit code 101."

classify() { run bash "$SCRIPTS/ci-outage.sh" classify 9 1; }

@test "ci-outage: a download answered with a 503 is an outage" {
  LOG_11="$mise_503" classify
  [ "$status" -eq 0 ]
  [ "$output" = outage ]
}

@test "ci-outage: reads the log with a gh that refuses escape sequences" {
  ESCAPES=1 LOG_11="$mise_503" classify
  [ "$status" -eq 0 ]
  [ "$output" = outage ]
}

@test "ci-outage: says so when a log cannot be read, and calls it other" {
  NO_LOG=1 run --separate-stderr bash "$SCRIPTS/ci-outage.sh" classify 9 1
  [ "$output" = other ]
  [[ "$stderr" == *"Could not read the log of job 11: HTTP 404"* ]]
}

@test "ci-outage: the other recognised outage errors" {
  for line in 'curl: (22) The requested URL returned error: 502' 'curl: (28) Operation timed out' \
    "fatal: unable to access 'https://github.com/a/b/': The requested URL returned error: 500" 'npm error code ETIMEDOUT' \
    '##[error]Response status code does not indicate success: 503 (Service Unavailable).'; do
    LOG_11="${ts}${line}" classify
    [ "$output" = outage ] || { echo "not an outage: $line"; return 1; }
  done
}

@test "ci-outage: an npm 404 for a tarball is transient, not an outage" {
  LOG_11="$npm_404" classify
  [ "$output" = transient ]
}

@test "ci-outage: an ordinary failure is other, and one such job decides the run" {
  LOG_11="$assertion" classify
  [ "$output" = other ]
  FAILED="11 12" LOG_11="$mise_503" LOG_12="$assertion" classify
  [ "$output" = other ]
}

@test "ci-outage: an error text quoted inside test output is not an outage" {
  LOG_11="${ts}# curl: (22) The requested URL returned error: 503"$'\n'"${ts}##[error]Process completed with exit code 1." classify
  [ "$output" = other ]
}

@test "ci-outage: an outage long before the error does not count" {
  LOG_11="${mise_503%%$'\n'*}"$'\n'"$(for i in $(seq 40); do echo "${ts}line $i"; done)"$'\n'"${assertion}" classify
  [ "$output" = other ]
}

@test "ci-outage: a run with no failed job is other" {
  FAILED="" classify
  [ "$output" = other ]
}

@test "ci-outage: comments once, with a checkbox and the run's link, and never the log's text" {
  LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" comment abc
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/issues/55/comments"
  assert_file_has "$STUB_DIR/body.md" "- [ ] Re-run the failed jobs"
  assert_file_has "$STUB_DIR/body.md" "[CI: Testing](https://github.com/owner/name/actions/runs/9), attempt 2"
  assert_file_has "$STUB_DIR/body.md" "<!-- ci-outage -->"
  refute_file_has "$STUB_DIR/body.md" "githubusercontent"
}

@test "ci-outage: updates the comment it already wrote" {
  COMMENT_ID=5 LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" comment abc
  assert_called "gh api -X PATCH repos/owner/name/issues/comments/5"
  refute_called "-X POST repos/owner/name/issues/55/comments"
}

@test "ci-outage: offers no checkbox once the attempts are used up" {
  RUNS=$'9\x1f4\x1fCI: Testing\x1fhttps://x\n' LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" comment abc
  refute_file_has "$STUB_DIR/body.md" "- [ ]"
}

@test "ci-outage: says nothing when the commit has no open pull request" {
  PR="" LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" comment abc
  [ "$status" -eq 0 ]
  refute_called "/comments"
}

@test "ci-outage: a tick by someone with write access re-runs the outage runs" {
  LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" rerun 55 5 ann
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/actions/runs/9/rerun-failed-jobs"
  assert_file_has "$STUB_DIR/body.md" "Re-run asked for by ann"
  refute_file_has "$STUB_DIR/body.md" "- [x]"
}

@test "ci-outage: a tick does not re-run a run that failed for another reason" {
  LOG_11="$assertion" run bash "$SCRIPTS/ci-outage.sh" rerun 55 5 ann
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
}

@test "ci-outage: ignores a tick without write access" {
  PERMISSION=read LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" rerun 55 5 ann
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  refute_called "PATCH"
}

@test "ci-outage: ignores a comment that is not the workflow's own" {
  AUTHOR=mallory LOG_11="$mise_503" run bash "$SCRIPTS/ci-outage.sh" rerun 55 5 ann
  refute_called "rerun-failed-jobs"
}

@test "ci-outage: refuses an unknown command" {
  run bash "$SCRIPTS/ci-outage.sh" nope
  [ "$status" -eq 2 ]
}
