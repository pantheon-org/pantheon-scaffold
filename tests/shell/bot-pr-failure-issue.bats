#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  export RUN_ID=7 REPORT="$BATS_TEST_TMPDIR/report.md" DEFAULT_BRANCH=main
  export PRIORITY_FIELD_ID=101 EFFORT_FIELD_ID=102 READINESS_FIELD_ID=103
  # RUN: the run gh returns. PR: the pull request. JOBS: the attempt's jobs. LOOKUP: the pull request number found by head branch.
  # ISSUES: every issue (number, state, stateReason, body); OPEN: the open ones (number, body). COMMENTS: the bodies of an issue's
  # comments. SHA_RUNS: the pull request runs on a commit; SHA_JOBS: the jobs of a cancelled one. Each job's log is the file $STUB_DIR/log-<job id>.
  export GH_KNOWS_FLAG=1 LOG_FAILS=""
  export RUN PR JOBS LOOKUP="" ISSUES="[]" OPEN="[]" COMMENTS="" SHA_RUNS='{"workflow_runs":[]}' SHA_JOBS='{"jobs":[]}' SHA_JOBS_FAIL="" PR_UNREADABLE="" CREATE_NUMBER=42
  RUN="$(run_json ci 1 '[{"number":5,"base":{"ref":"main"}}]')"
  PR="$(pr_json Bot open abc1234def)"
  JOBS="$(jobs_json '[{"id":11,"name":"Shell tests","conclusion":"failure","runner_name":"GitHub Actions 3","labels":["ubuntu-latest"],"steps":[{"name":"Set up job","conclusion":"success"},{"name":"Run bats","conclusion":"failure"}]}]')"
  printf '%s\n' "2026-12-21T10:00:00.0000000Z setup" "2026-12-21T10:00:01.0000000Z not ok 126 guide header" \
    "2026-12-21T10:00:02.0000000Z ##[error]Process completed with exit code 1." > "$STUBS/log-11"
  stub gh '
record_body() { while [ "$#" -gt 0 ]; do [ "$1" = "--body-file" ] && cp "$2" "$STUB_DIR/$NAME"; shift; done; }
case "$*" in
  "api repos/owner/name/actions/runs/7") printf "%s\n" "$RUN" ;;
  "api repos/owner/name/pulls?head="*"&state=open&per_page=1") if [ -n "$LOOKUP" ]; then echo "[{\"number\":$LOOKUP}]"; else echo "[]"; fi ;;
  "api repos/owner/name/pulls?head="*"&state=all&per_page=1") echo "[{\"number\":5}]" ;;
  "api repos/owner/name/commits/abc1234def/pulls") printf "%s\n" "${COMMIT_PRS:-[]}" ;;
  "api repos/owner/name/pulls/${PR_UNREADABLE:-none}") echo "HTTP 502" >&2; exit 1 ;;
  "api repos/owner/name/pulls/"*) printf "%s\n" "$PR" ;;
  "api repos/owner/name/actions/runs/7/attempts/"*"/jobs?per_page=100") printf "%s\n" "$JOBS" ;;
  "api --help") if [ -n "$GH_KNOWS_FLAG" ]; then echo "  --allow-escape-sequences  Print a response that holds terminal escape sequences"; else echo "  --jq string"; fi ;;
  "api --allow-escape-sequences repos/owner/name/actions/jobs/"*"/logs" | "api repos/owner/name/actions/jobs/"*"/logs")
    [ -z "$LOG_FAILS" ] || { echo "the response contains terminal escape sequences" >&2; exit 1; }
    for a in "$@"; do case "$a" in repos/*) id="${a#repos/owner/name/actions/jobs/}" ;; esac; done; cat "$STUB_DIR/log-${id%/logs}" ;;
  "api repos/owner/name/actions/runs?head_sha="*"&event=pull_request&per_page=100") printf "%s\n" "$SHA_RUNS" ;;
  "api repos/owner/name/actions/runs/"*"/jobs?filter=latest&per_page=100") [ -z "${SHA_JOBS_FAIL:-}" ] || exit 1; printf "%s\n" "$SHA_JOBS" ;;
  "issue list --repo owner/name --state all --limit 500 --json number,state,stateReason,body") printf "%s\n" "$ISSUES" ;;
  "issue list --repo owner/name --state open --limit 500 --json number,body") printf "%s\n" "$OPEN" ;;
  "api repos/owner/name/issues/"*"/comments?per_page=100") printf "%s\n" "${COMMENTS:-[]}" ;;
  "issue comment "*) NAME="comment-$3.md" record_body "$@" ;;
  "issue create --repo owner/name "*) NAME=issue-body.md record_body "$@"; echo "https://github.com/owner/name/issues/$CREATE_NUMBER" ;;
  "issue edit "*) NAME="edit-$3.md" record_body "$@" ;;
  "issue reopen "* | "issue close "*) : ;;
  "api -X POST repos/owner/name/issues/"*"/issue-field-values --input -") cat >> "$STUB_DIR/field-payloads"; echo >> "$STUB_DIR/field-payloads" ;;
  "api graphql "*setIssueStatus*) [ -z "${STATUS_FAILS:-}" ] || { echo "status write refused" >&2; exit 1; } ;;
  "api graphql "*planningStatuses*) printf "%s\n" "{\"data\":{\"repository\":{\"issue\":{\"id\":\"I_NEW\",\"status\":null},\"planningStatuses\":{\"nodes\":[{\"id\":\"IS_T\",\"name\":\"Todo\",\"category\":{\"key\":\"planned\"}}]}}}}" ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

# run_json <workflow> <attempt> <pull_requests JSON> [head branch]: a finished run of a pull request on commit abc1234def.
run_json() {
  jq -cn --arg name "$1" --argjson attempt "$2" --argjson prs "$3" --arg branch "${4:-renovate/age-1.x}" \
    '{id: 7, name: $name, run_attempt: $attempt, head_sha: "abc1234def", head_branch: $branch, event: "pull_request",
      html_url: "https://github.com/owner/name/actions/runs/7", pull_requests: $prs, head_repository: {owner: {login: "owner"}}}'
}

# pr_json <author type> <state> <head sha>: pull request #5 opened by renovate[bot] (or a person).
pr_json() {
  jq -cn --arg type "$1" --arg state "$2" --arg sha "$3" \
    '{number: 5, state: $state, user: {login: (if $type == "Bot" then "renovate[bot]" else "someone" end), type: $type}, head: {sha: $sha}}'
}

jobs_json() { jq -cn --argjson jobs "$1" '{jobs: $jobs}'; }

# cancelled_jobs <conclusion of the first job>: the jobs of a cancelled run: one that ran to <conclusion> and one the cancel stopped.
cancelled_jobs() {
  jobs_json '[{"id":11,"name":"Features (Rust) linux-arm64","conclusion":"'"$1"'","runner_name":"GitHub Actions 3","labels":["ubuntu-latest"],"steps":[{"name":"Run ./.github/actions/setup-mise","conclusion":"'"$1"'"}]},{"id":12,"name":"Baseline render","conclusion":"cancelled","runner_name":"GitHub Actions 4","labels":["ubuntu-latest"],"steps":[]}]'
}

marker='<!-- bot-pr-failure: 5 -->'

gathered() { run bash "$SCRIPTS/bot-pr-failure-issue.sh" gather; }

@test "gather: a run that fail-fast cancelled reports its failed job, not the jobs the cancel stopped" {
  RUN="$(run_json ci 1 '[{"number":5,"base":{"ref":"main"}}]' | jq -c '.conclusion = "cancelled"')"
  JOBS="$(cancelled_jobs failure)" gathered
  [ "$status" -eq 0 ]
  assert_file_has "$REPORT" '### `Features (Rust) linux-arm64`'
  run ! grep -qF 'Baseline render' "$REPORT"
}

@test "gather: a cancelled run with no failed job writes nothing" {
  RUN="$(run_json ci 1 '[{"number":5,"base":{"ref":"main"}}]' | jq -c '.conclusion = "cancelled"')"
  JOBS="$(cancelled_jobs success)" gathered
  [ "$status" -eq 0 ]
  [ ! -e "$REPORT" ]
  assert_output_has "No job failed"
}

@test "gather: a cancelled run that a newer commit replaced writes nothing, even with a failed job" {
  RUN="$(run_json ci 1 '[{"number":5,"base":{"ref":"main"}}]' | jq -c '.conclusion = "cancelled"')"
  PR="$(pr_json Bot open 999newhead)" JOBS="$(cancelled_jobs failure)" gathered
  [ "$status" -eq 0 ]
  [ ! -e "$REPORT" ]
  assert_output_has "stale"
}

@test "gather: writes a report naming the run, the pull request, the failed job and step, and the error lines" {
  gathered
  [ "$status" -eq 0 ]
  assert_file_has "$REPORT" '[`ci` run 7](https://github.com/owner/name/actions/runs/7) failed on bot pull request #5'
  assert_file_has "$REPORT" '### `Shell tests`'
  assert_file_has "$REPORT" 'Failed step: `Run bats`'
  assert_file_has "$REPORT" 'not ok 126 guide header'
  assert_file_has "$REPORT" '##[error]Process completed with exit code 1.'
  run ! grep -q '2026-12-21T10:00' "$REPORT"
  assert_file_has "$GITHUB_OUTPUT" 'pr=5'
  assert_file_has "$GITHUB_OUTPUT" 'report='
}

@test "gather: finds the pull request by head branch when the run lists none" {
  RUN="$(run_json ci 1 '[]')" LOOKUP=5 gathered
  [ "$status" -eq 0 ]
  assert_called "api repos/owner/name/pulls?head=owner:renovate/age-1.x&state=open&per_page=1"
  assert_file_has "$GITHUB_OUTPUT" 'pr=5'
}

@test "gather: reports nothing for a run that belongs to no open pull request, such as a push to main" {
  RUN="$(run_json ci 1 '[]' main)" gathered
  [ "$status" -eq 0 ]
  assert_output_has "Run 7 belongs to no open pull request"
  [ ! -s "$GITHUB_OUTPUT" ]
}

@test "gather: reports nothing for a pull request a person opened" {
  PR="$(pr_json User open abc1234def)" gathered
  [ "$status" -eq 0 ]
  assert_output_has "#5 was opened by someone, not a bot"
  [ ! -s "$GITHUB_OUTPUT" ]
}

@test "gather: reports nothing for a run on a commit the pull request has moved past" {
  PR="$(pr_json Bot open 999newhead)" gathered
  [ "$status" -eq 0 ]
  assert_output_has "the run is stale"
  [ ! -s "$GITHUB_OUTPUT" ]
}

@test "gather: leaves a ci run whose failed jobs are all runnerless macOS jobs to retry-runnerless" {
  JOBS="$(jobs_json '[{"id":12,"name":"Rust binary darwin-arm64","conclusion":"cancelled","runner_name":"","labels":["macos-latest"],"steps":[]}]')" gathered
  [ "$status" -eq 0 ]
  assert_output_has "retry-runnerless re-runs it"
  [ ! -s "$GITHUB_OUTPUT" ]
}

@test "gather: reports runnerless macOS jobs once the retries are used up" {
  printf '%s\n' "no log" > "$STUBS/log-12"
  RUN="$(run_json ci 3 '[{"number":5,"base":{"ref":"main"}}]')" \
    JOBS="$(jobs_json '[{"id":12,"name":"Rust binary darwin-arm64","conclusion":"cancelled","runner_name":"","labels":["macos-latest"],"steps":[]}]')" gathered
  [ "$status" -eq 0 ]
  assert_file_has "$REPORT" '### `Rust binary darwin-arm64`'
  assert_file_has "$REPORT" 'Failed step: no step ran'
}

@test "gather: uses the same attempt limit as retry-runnerless" {
  grep -qF 'max="${MAX_ATTEMPTS:-3}"' "$SCRIPTS/retry-runnerless-jobs.sh"
  grep -qF 'max="${MAX_ATTEMPTS:-3}"' "$SCRIPTS/bot-pr-failure-issue.sh"
}

@test "gather: a hostile log cannot close the fence or forge the issue marker" {
  printf '%s\n' '```' '<!-- bot-pr-failure: 9 -->' '`````' '##[error]boom' > "$STUBS/log-11"
  gathered
  [ "$status" -eq 0 ]
  assert_file_has "$REPORT" '``````text'
  run ! grep -qF '<!-- bot-pr-failure' "$REPORT"
  assert_file_has "$REPORT" '< !-- bot-pr-failure: 9 -->'
}

@test "gather: asks gh to print a job log that holds escape sequences, when gh knows the flag" {
  gathered
  [ "$status" -eq 0 ]
  assert_called "gh api --allow-escape-sequences repos/owner/name/actions/jobs/11/logs"
  assert_file_has "$REPORT" "##[error]Process completed with exit code 1."
}

@test "gather: leaves the flag out for a gh that does not know it" {
  GH_KNOWS_FLAG="" gathered
  [ "$status" -eq 0 ]
  assert_called "gh api repos/owner/name/actions/jobs/11/logs"
  refute_called "--allow-escape-sequences repos"
  assert_file_has "$REPORT" "not ok 126 guide header"
}

@test "gather: strips terminal escape sequences from the log" {
  printf '\033[31mred text\033[0m\n##[error]\033[1mboom\033[0m\n' > "$STUBS/log-11"
  gathered
  [ "$status" -eq 0 ]
  assert_file_has "$REPORT" "##[error]boom"
  assert_file_has "$REPORT" "red text"
  run ! grep -q "$(printf '\033')" "$REPORT"
}

@test "gather: a log that cannot be read is a warning, and the report says so" {
  LOG_FAILS=1 gathered
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not read the log of job 11"
  assert_file_has "$REPORT" "The job's log could not be read; open the run."
}

@test "gather: keeps at most 40 lines of a job's log, cut on line boundaries" {
  for i in $(seq 1 60); do echo "##[error]line $i é"; done > "$STUBS/log-11"
  gathered
  [ "$status" -eq 0 ]
  [ "$(grep -c '##\[error\]line' "$REPORT")" -eq 40 ]
  assert_file_has "$REPORT" '##[error]line 40 é'
}

@test "file: files one Bug with the marker, the report, the Bug sections, the three fields and the planned Status" {
  echo "the report" > "$REPORT"
  PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_called "issue create --repo owner/name --type Bug --title ci: bot pull request #5 is red --body-file"
  [ "$(head -n 1 "$STUBS/issue-body.md")" = "$marker" ]
  assert_file_has "$STUBS/issue-body.md" "the report"
  assert_file_has "$STUBS/issue-body.md" "## Consumer impact"
  assert_file_has "$STUBS/issue-body.md" "## Acceptance criteria"
  assert_file_has "$STUBS/issue-body.md" "## Conditions of satisfaction"
  # The backlog check ends a section at any line starting with "#", so the answer must not open with the pull request number (#851).
  answer="$(awk '/^## Conditions of satisfaction$/ { found = 1; next } found && NF { print; exit }' "$STUBS/issue-body.md")"
  [ "$answer" = "Pull request #5 is green or closed, and this issue says why it was red." ]
  assert_file_has "$STUBS/issue-body.md" "<!-- bot-pr-failure-run: 7 -->"
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":101,"value":"High"}]}'
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":102,"value":"Medium"}]}'
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":103,"value":"Ready"}]}'
  assert_called "-f issue=I_NEW -f status=IS_T"
}

@test "file: a refused Status is a warning, and the Bug is still filed with its fields" {
  echo "the report" > "$REPORT"
  STATUS_FAILS=1 PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_output_has "Filed https://github.com/owner/name/issues/42."
  assert_output_has "::warning::Could not set the Status of #42 to Todo: status write refused"
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":101,"value":"High"}]}'
}

@test "file: a second red run comments on the open issue and files no second one" {
  echo "the second report" > "$REPORT"
  ISSUES="$(jq -cn --arg m "$marker" '[{number: 30, state: "OPEN", stateReason: null, body: ($m + "\nold")}]')" \
    PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  refute_called "issue create"
  assert_file_has "$STUBS/comment-30.md" "the second report"
  assert_file_has "$STUBS/comment-30.md" "<!-- bot-pr-failure-run: 7 -->"
}

@test "file: the same run is never added twice" {
  echo "the report" > "$REPORT"
  ISSUES="$(jq -cn --arg m "$marker" '[{number: 30, state: "OPEN", stateReason: null, body: $m}]')" \
    COMMENTS='[{"body":"x\n<!-- bot-pr-failure-run: 7 -->"}]' PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  refute_called "issue comment"
  assert_output_has "#30 already has run 7"
}

@test "file: a red run after a green close reopens the issue instead of filing another" {
  echo "red again" > "$REPORT"
  ISSUES="$(jq -cn --arg m "$marker" '[{number: 30, state: "CLOSED", stateReason: "COMPLETED", body: $m}]')" \
    PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_called "issue reopen 30 --repo owner/name"
  assert_file_has "$STUBS/comment-30.md" "red again"
  refute_called "issue create"
  # GitHub leaves a reopened issue at Backlog, which the backlog page does not rank (#1066). Priority and Effort stay as they are.
  assert_called "-F number=30"
  assert_called "-f issue=I_NEW -f status=IS_T"
  refute_called "issue-field-values"
}

@test "file: a refused Status on a reopened issue is a warning, and the run is still added" {
  echo "red again" > "$REPORT"
  ISSUES="$(jq -cn --arg m "$marker" '[{number: 30, state: "CLOSED", stateReason: "COMPLETED", body: $m}]')" \
    STATUS_FAILS=1 PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not set the Status of #30 to Todo: status write refused"
  assert_file_has "$STUBS/comment-30.md" "red again"
}

@test "file: a marker in the middle of another issue's body does not count" {
  echo "the report" > "$REPORT"
  ISSUES="$(jq -cn --arg m "$marker" '[{number: 30, state: "OPEN", stateReason: null, body: ("quoted\n" + $m)}]')" \
    PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_called "issue create"
}

@test "file: an issue filed beside an older open one is closed as superseded by it" {
  echo "the report" > "$REPORT"
  OPEN="$(jq -cn --arg m "$marker" '[{number: 42, body: $m}, {number: 41, body: $m}]')" \
    PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/comment-41.md" "the report"
  assert_file_has "$STUBS/edit-42.md" "Superseded-by: #41"
  assert_called "issue close 42 --repo owner/name --reason not planned"
}

@test "file: a dry run writes the issue it would file to the job summary and writes nothing" {
  echo "the report" > "$REPORT"
  DRY_RUN=1 PR_NUMBER=5 run bash "$SCRIPTS/bot-pr-failure-issue.sh" file
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_STEP_SUMMARY" "ci: bot pull request #5 is red"
  assert_file_has "$GITHUB_STEP_SUMMARY" "the report"
  refute_called "issue "
}

@test "dry-run: gathers a past run of a closed pull request and shows the issue without writing" {
  PR="$(pr_json Bot closed 000oldhead)" run bash "$SCRIPTS/bot-pr-failure-issue.sh" dry-run
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_STEP_SUMMARY" '### `Shell tests`'
  refute_called "issue "
}

@test "dry-run: finds a closed pull request by head branch when its old run lists none" {
  RUN="$(run_json shell-tests 1 '[]')" PR="$(pr_json Bot closed 000oldhead)" run bash "$SCRIPTS/bot-pr-failure-issue.sh" dry-run
  [ "$status" -eq 0 ]
  assert_called "api repos/owner/name/pulls?head=owner:renovate/age-1.x&state=all&per_page=1"
  assert_file_has "$GITHUB_STEP_SUMMARY" "ci: bot pull request #5 is red"
  refute_called "issue "
}

@test "dry-run: names the pull request that held the run's commit, not the newest one on a reused branch" {
  RUN="$(run_json ci 1 '[]' release-please--branches--main)"
  COMMIT_PRS='[{"number":3}]' run bash "$SCRIPTS/bot-pr-failure-issue.sh" dry-run
  [ "$status" -eq 0 ]
  assert_called "api repos/owner/name/pulls/3"
  refute_called "pulls?head="
}

@test "close-green: closes the issue when every pull request run on the head commit has passed" {
  RUN="$(run_json testing 1 '[{"number":5,"base":{"ref":"main"}}]')"
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"name":"ci","run_number":4,"status":"completed","conclusion":"failure"},{"name":"ci","run_number":5,"status":"completed","conclusion":"success"},{"name":"testing","run_number":9,"status":"completed","conclusion":"skipped"}]}' \
    run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/comment-30.md" "passed on commit \`abc1234\`"
  assert_called "issue close 30 --repo owner/name --reason completed"
}

@test "close-green: leaves the issue open while a run on the head commit is still red" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"name":"ci","run_number":5,"status":"completed","conclusion":"success"},{"name":"shell-tests","run_number":2,"status":"completed","conclusion":"failure"}]}' \
    run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  refute_called "issue close"
  assert_output_has "still red"
}

@test "close-green: leaves the issue open while a run on the head commit is still running" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"name":"ci","run_number":5,"status":"in_progress","conclusion":null}]}' \
    run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  refute_called "issue close"
  assert_output_has "still running"
}

@test "close-green: does nothing for a stale run" {
  PR="$(pr_json Bot open 999newhead)" OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  refute_called "issue close"
}

@test "close-green: leaves the issue open while a cancelled run on the head commit has a failed job" {
  RUN="$(run_json testing 1 '[{"number":5,"base":{"ref":"main"}}]')"
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"id":8,"name":"ci","run_number":5,"status":"completed","conclusion":"cancelled"},{"id":9,"name":"testing","run_number":9,"status":"completed","conclusion":"success"}]}' \
    SHA_JOBS="$(cancelled_jobs failure)" run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  refute_called "issue close"
  assert_output_has "ci still red"
  assert_called "api repos/owner/name/actions/runs/8/jobs?filter=latest&per_page=100"
}

@test "close-green: a cancelled run with no failed job does not keep the issue open" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"id":8,"name":"ci","run_number":5,"status":"completed","conclusion":"cancelled"}]}' \
    SHA_JOBS="$(cancelled_jobs success)" run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -eq 0 ]
  assert_called "issue close 30 --repo owner/name --reason completed"
}

@test "close-green: closes nothing when the jobs of a cancelled run cannot be read" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" \
    SHA_RUNS='{"workflow_runs":[{"id":8,"name":"ci","run_number":5,"status":"completed","conclusion":"cancelled"}]}' \
    SHA_JOBS_FAIL=1 run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-green
  [ "$status" -ne 0 ]
  refute_called "issue close"
}

# closed_pr <merged_at JSON>: pull request #5 once it is closed. A null merged_at is a close without a merge.
closed_pr() { pr_json Bot closed abc1234def | jq -c --argjson merged "$1" '.merged_at = $merged'; }

close_closed() { run bash "$SCRIPTS/bot-pr-failure-issue.sh" close-closed; }

@test "close-closed: closes the open issue as completed and says the pull request merged" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" PR="$(closed_pr '"2026-12-29T15:00:00Z"')" close_closed
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/comment-30.md" "#5 was merged."
  assert_called "issue close 30 --repo owner/name --reason completed"
}

@test "close-closed: closes every open issue of the pull request, so a duplicate filed at the same moment does not stay open" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 31, body: $m}, {number: 30, body: $m}, {number: 29, body: "other"}]')" \
    PR="$(closed_pr '"2026-12-29T15:00:00Z"')" close_closed
  [ "$status" -eq 0 ]
  assert_called "issue close 30 --repo owner/name --reason completed"
  assert_called "issue close 31 --repo owner/name --reason completed"
  refute_called "issue close 29"
}

@test "close-closed: says when the pull request was closed without merging" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" PR="$(closed_pr null)" close_closed
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/comment-30.md" "#5 was closed without merging."
}

@test "close-closed: leaves the issue of a pull request that is still open" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 30, body: $m}]')" close_closed
  [ "$status" -eq 0 ]
  refute_called "issue close"
}

@test "close-closed: reads no pull request when no open issue has a marker on its first line" {
  OPEN="$(jq -cn --arg m "$marker" '[{number: 29, body: ("quoted\n" + $m)}, {number: 28, body: null}]')" close_closed
  [ "$status" -eq 0 ]
  refute_called "api repos/owner/name/pulls/"
  refute_called "issue close"
}

@test "close-closed: a pull request it cannot read does not stop the others, and fails the run" {
  OPEN="$(jq -cn '[{number: 40, body: "<!-- bot-pr-failure: 4 -->"}, {number: 30, body: "<!-- bot-pr-failure: 5 -->"}]')" \
    PR="$(closed_pr null)" PR_UNREADABLE=4 close_closed
  [ "$status" -eq 1 ]
  assert_output_has "Could not read pull request #4"
  assert_called "issue close 30 --repo owner/name --reason completed"
  refute_called "issue close 40"
}

@test "bot-pr-failure-issue: an unknown mode is a usage error" {
  run bash "$SCRIPTS/bot-pr-failure-issue.sh" frobnicate
  [ "$status" -eq 2 ]
  assert_output_has "usage: bot-pr-failure-issue.sh"
}
