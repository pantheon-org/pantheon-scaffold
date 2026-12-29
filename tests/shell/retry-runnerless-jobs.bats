#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  export RUN_ID=7 RUN_ATTEMPT=1 HEAD_BRANCH=feature
  # JOBS: the lines, fields joined by the unit separator, (name, runner, labels, step count) gh prints for the failed jobs of the attempt.
  # LATEST: the id of the newest ci run on the branch. RERUN_FAILS: the re-run call fails.
  # ISSUES: the open and closed issues gh lists; ISSUE_FAILS: creating the issue fails.
  # OPEN_ISSUES: the open issues (number, title) gh lists for a workflow other than ci; COMMENTS: the bodies of that issue's comments.
  export RELEASE_PRERELEASE="" RELEASE_ERROR="" LATEST_TAG=v1.1.0 COMMENT_FAILS="" JOBS="" LATEST=7 RERUN_FAILS="" ISSUES="[]" ISSUE_FAILS="" OPEN_ISSUES="[]" COMMENTS=""
  export RUN_URL="https://github.com/owner/name/actions/runs/7"
  # VERDICT: what ci-outage.sh says about the run. COMMENT_BROKEN: writing the outage comment fails.
  export HEAD_SHA=abc VERDICT=other COMMENT_BROKEN="" OUTAGE_SCRIPT="$BATS_TEST_TMPDIR/outage.sh"
  printf '%s\n' 'echo "ci-outage $*" >> "$CALLS_LOG"' 'case "$1" in classify) echo "$VERDICT" ;; comment) [ -z "$COMMENT_BROKEN" ] ;; esac' > "$OUTAGE_SCRIPT"
  stub gh '
case "$*" in
  "api repos/owner/name/actions/runs/7/attempts/"*"/jobs?per_page=100 --jq "*) printf "%b" "$JOBS" ;;
  "api repos/owner/name/actions/workflows/"*"/runs?branch=$HEAD_BRANCH&per_page=1 --jq "*) echo "$LATEST" ;;
  "api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs") [ -z "$RERUN_FAILS" ] || exit 1 ;;
  "issue list --repo owner/name --state all --limit 500 --json number,body") printf "%s\n" "$ISSUES" ;;
  "issue list --repo owner/name --state open --limit 500 --json number,title") printf "%s\n" "$OPEN_ISSUES" ;;
  "api repos/owner/name/issues/"*"/comments?per_page=100 --jq "*) printf "%s\n" "$COMMENTS" ;;
  "api repos/owner/name/pulls?head=owner:release-please--branches--main&state=open&per_page=1 --jq "*) echo "${PR_NUMBER-55}" ;;
  "api repos/owner/name/issues/55/comments?per_page=100 --jq "*) printf "%s\n" "$COMMENTS" ;;
  "api -X POST repos/owner/name/issues/55/comments -F body=@"*)
    printf "%s\n" "$*" >> "$STUB_DIR/rest-comment-args"
    while [ "$#" -gt 0 ]; do
      case "$1" in body=@*) cp "${1#body=@}" "$STUB_DIR/comment-body.md" ;; esac
      shift
    done
    [ -z "$COMMENT_FAILS" ] || { echo "HTTP 403: Resource not accessible" >&2; exit 1; } ;;
  "api repos/owner/name/releases/tags/v1.2.0 --jq .prerelease")
    [ -z "$RELEASE_ERROR" ] || { echo "HTTP 502" >&2; exit 1; }
    [ -n "$RELEASE_PRERELEASE" ] || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; }
    echo "$RELEASE_PRERELEASE" ;;
  "api repos/owner/name/releases/latest --jq .tag_name") echo "$LATEST_TAG" ;;
  "issue comment "*)
    while [ "$#" -gt 0 ]; do
      if [ "$1" = "--body-file" ]; then cp "$2" "$STUB_DIR/comment-body.md"; fi
      shift
    done ;;
  "issue create --repo owner/name "*)
    printf "%s\n" "$*" >> "$STUB_DIR/issue-create-args"
    while [ "$#" -gt 0 ]; do
      if [ "$1" = "--body-file" ]; then cp "$2" "$STUB_DIR/issue-body.md"; fi
      shift
    done
    [ -z "$ISSUE_FAILS" ] || exit 1
    echo "https://github.com/owner/name/issues/42" ;;
  "api -X POST repos/owner/name/issues/42/issue-field-values --input -") echo "field token: $GH_TOKEN" >> "$CALLS_LOG"; cat >> "$STUB_DIR/field-payloads"; echo >> "$STUB_DIR/field-payloads" ;;
  "api graphql "*setIssueStatus*) echo "status token: $GH_TOKEN" >> "$CALLS_LOG"; [ -z "${STATUS_FAILS:-}" ] || { echo "status write refused" >&2; exit 1; } ;;
  "api graphql "*planningStatuses*) printf "%s\n" "{\"data\":{\"repository\":{\"issue\":{\"id\":\"I_NEW\",\"status\":null},\"planningStatuses\":{\"nodes\":[{\"id\":\"IS_T\",\"name\":\"Todo\",\"category\":{\"key\":\"planned\"}}]}}}}" ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

runnerless_mac='Rust binary darwin-arm64\x1f\x1fmacos-latest\x1f0\n'

@test "retry-runnerless-jobs: re-runs the failed jobs when the only one is a macOS job that never got a runner" {
  JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs"
  assert_output_has "Re-running the failed jobs of run 7 (attempt 1 of 3)"
  assert_file_has "$GITHUB_STEP_SUMMARY" "Rust binary darwin-arm64"
}

@test "retry-runnerless-jobs: does not retry when a job ran on a runner and failed" {
  JOBS="$runnerless_mac"'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "Not retrying: Docs drift ran on a runner and failed."
}

@test "retry-runnerless-jobs: does not retry a Linux job that never got a runner" {
  JOBS='Rust binary linux-x64\x1f\x1fubuntu-latest\x1f0\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "Not retrying: Rust binary linux-x64 is not a macOS job."
}

@test "retry-runnerless-jobs: stops at the last attempt and says so" {
  RUN_ATTEMPT=3 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "::warning title=No macOS runner::"
}

@test "retry-runnerless-jobs: leaves a run that a newer run on the branch replaced" {
  LATEST=8 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "Not retrying: run 8 replaced run 7 on feature."
}

@test "retry-runnerless-jobs: says so and stops when no job failed" {
  run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "No job failed in attempt 1 of run 7."
}

@test "retry-runnerless-jobs: fails when the re-run is refused" {
  RERUN_FAILS=1 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
}

@test "retry-runnerless-jobs: files one bug issue when a main run fails on a runner" {
  HEAD_BRANCH=main JOBS=$'Rust binary darwin-arm64\x1f\x1fmacos-latest\x1f0\nDocs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' \
    run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "Not retrying: Docs drift ran on a runner and failed."
  assert_output_has "Filed issue https://github.com/owner/name/issues/42."
  assert_called "issue create --repo owner/name --type Bug --title ci: main run 7 is red --body-file "
  assert_file_has "$STUBS/issue-create-args" "--type Bug"
  assert_file_has "$STUBS/issue-body.md" "[ci run 7](https://github.com/owner/name/actions/runs/7) on \`main\`"
  assert_file_has "$STUBS/issue-body.md" "- \`Rust binary darwin-arm64\`"
  assert_file_has "$STUBS/issue-body.md" "- \`Docs drift\`"
  assert_file_has "$STUBS/issue-body.md" "<!-- ci-failure: 7 -->"
  assert_file_has "$STUBS/issue-body.md" "## Consumer impact"
}

@test "retry-runnerless-jobs: gives the red-main issue Priority Urgent, Effort Medium, Readiness Ready and the planned Status" {
  export PRIORITY_FIELD_ID=101 EFFORT_FIELD_ID=102 READINESS_FIELD_ID=103
  HEAD_BRANCH=main ISSUES_TOKEN=issues-token JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' \
    run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":101,"value":"Urgent"}]}'
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":102,"value":"Medium"}]}'
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":103,"value":"Ready"}]}'
  assert_called "field token: issues-token"
  assert_called "-f issue=I_NEW -f status=IS_T"
  assert_called "status token: issues-token"
}

@test "retry-runnerless-jobs: a refused Status is a warning, and the red-main issue is still filed with its fields" {
  export PRIORITY_FIELD_ID=101 EFFORT_FIELD_ID=102 READINESS_FIELD_ID=103 STATUS_FAILS=1
  HEAD_BRANCH=main JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Filed issue https://github.com/owner/name/issues/42."
  assert_output_has "::warning::Could not set the Status of #42 to Todo: status write refused"
  assert_file_has "$STUBS/field-payloads" '{"issue_field_values":[{"field_id":101,"value":"Urgent"}]}'
}

@test "retry-runnerless-jobs: does not file another issue for a run that already has one" {
  HEAD_BRANCH=main ISSUES='[{"number":12,"body":"<!-- ci-failure: 7 -->"}]' \
    JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Issue #12 already tracks run 7."
  refute_called "issue create"
}

@test "retry-runnerless-jobs: does not file an issue for a pull request failure" {
  JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue list"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: files one issue when main still has no macOS runner at the last attempt" {
  HEAD_BRANCH=main RUN_ATTEMPT=3 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_output_has "::warning title=No macOS runner::"
  assert_output_has "Filed issue https://github.com/owner/name/issues/42."
  assert_file_has "$STUBS/issue-body.md" "- \`Rust binary darwin-arm64\`"
}

@test "retry-runnerless-jobs: does not file an issue on main when it is about to retry the run" {
  HEAD_BRANCH=main JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs"
  refute_called "issue list"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: uses ISSUES_TOKEN to file the issue when it is set" {
  stub gh '
case "$*" in
  "api repos/owner/name/actions/runs/7/attempts/"*"/jobs?per_page=100 --jq "*) printf "%b" "$JOBS" ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?branch=main&per_page=1 --jq "*) echo "$LATEST" ;;
  "issue list "*) echo "issue token: $GH_TOKEN" >> "$CALLS_LOG"; printf "%s\n" "$ISSUES" ;;
  "issue create "*) echo "issue token: $GH_TOKEN" >> "$CALLS_LOG"; echo "https://github.com/owner/name/issues/42" ;;
esac'
  HEAD_BRANCH=main ISSUES_TOKEN=issues-token JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' \
    run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "issue token: issues-token"
  refute_called "issue token: test-token"
}

@test "retry-runnerless-jobs: fails when the main failure issue cannot be created" {
  HEAD_BRANCH=main ISSUE_FAILS=1 JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' \
    run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::warning::Could not file an issue for run 7."
}

@test "retry-runnerless-jobs: fails when RUN_ID is not set" {
  run env -u RUN_ID bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
}

ran_and_failed=$'Mutation shard 3/8\x1fGitHub Actions 12\x1fubuntu-latest\x1f9\n'

@test "retry-runnerless-jobs: checks for a newer run of the workflow named by WORKFLOW_ID" {
  WORKFLOW_ID=123 WORKFLOW_NAME=mutation HEAD_BRANCH=main JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api repos/owner/name/actions/workflows/123/runs?branch=main&per_page=1"
}

@test "retry-runnerless-jobs: files a mutation issue in the workflow's own words when none is open" {
  WORKFLOW_ID=123 WORKFLOW_NAME=mutation HEAD_BRANCH=main JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "issue create --repo owner/name --type Bug --title mutation: main run 7 is red --body-file "
  assert_file_has "$STUBS/issue-body.md" "[mutation run 7](https://github.com/owner/name/actions/runs/7) on \`main\`"
  assert_file_has "$STUBS/issue-body.md" "the next \`mutation\` run on \`main\` is green"
  assert_file_has "$STUBS/issue-body.md" "- \`Mutation shard 3/8\`"
  assert_file_has "$STUBS/issue-body.md" "<!-- ci-failure: 7 -->"
  run grep -c "blocks a release" "$STUBS/issue-body.md"
  [ "$output" = 0 ]
}

@test "retry-runnerless-jobs: comments on the open mutation issue instead of filing another" {
  WORKFLOW_ID=123 WORKFLOW_NAME=mutation HEAD_BRANCH=main OPEN_ISSUES='[{"number":30,"title":"mutation: main run 5 is red"}]' \
    JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "issue comment 30 --repo owner/name --body-file "
  refute_called "issue create"
  assert_output_has "Added run 7 to issue #30."
  assert_file_has "$STUBS/comment-body.md" "[mutation run 7](https://github.com/owner/name/actions/runs/7) on \`main\`"
  assert_file_has "$STUBS/comment-body.md" "- \`Mutation shard 3/8\`"
  assert_file_has "$STUBS/comment-body.md" "<!-- ci-failure: 7 -->"
}

@test "retry-runnerless-jobs: does not comment twice for the same run" {
  WORKFLOW_ID=123 WORKFLOW_NAME=mutation HEAD_BRANCH=main OPEN_ISSUES='[{"number":30,"title":"mutation: main run 5 is red"}]' \
    COMMENTS='<!-- ci-failure: 7 -->' JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Issue #30 already tracks run 7."
  refute_called "issue comment"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: a red ci run files its own issue even when one is open" {
  HEAD_BRANCH=main OPEN_ISSUES='[{"number":30,"title":"ci: main run 5 is red"}]' \
    JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "--state open"
  refute_called "issue comment"
  assert_called "issue create --repo owner/name --type Bug --title ci: main run 7 is red"
  assert_file_has "$STUBS/issue-body.md" "no longer blocks a release"
}

@test "retry-runnerless-jobs: does not file a mutation issue for a pull request run" {
  WORKFLOW_ID=123 WORKFLOW_NAME=mutation JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue list"
  refute_called "issue create"
  refute_called "issue comment"
}

@test "retry-runnerless-jobs: comments on the release pull request when macOS retries run out" {
  HEAD_BRANCH=release-please--branches--main RUN_ATTEMPT=3 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "api -X POST repos/owner/name/issues/55/comments -F body=@"
  refute_called "issue comment"
  assert_file_has "$STUBS/comment-body.md" "Rust binary darwin-arm64"
  assert_file_has "$STUBS/comment-body.md" "<!-- ci-failure: 7 -->"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: comments on the release pull request when a job ran and failed" {
  HEAD_BRANCH=release-please--branches--main JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/comment-body.md" "Docs drift ran on a runner and failed."
}

@test "retry-runnerless-jobs: does not comment twice on the release pull request for the same run" {
  HEAD_BRANCH=release-please--branches--main COMMENTS='<!-- ci-failure: 7 -->' JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' \
    run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_output_has "#55 already carries the comment for run 7."
  refute_called "issue comment"
}

@test "retry-runnerless-jobs: fails when the release pull request cannot be found" {
  HEAD_BRANCH=release-please--branches--main PR_NUMBER='' JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
  assert_output_has "Could not find the open release pull request"
}

@test "retry-runnerless-jobs: does not comment on an ordinary pull request branch" {
  JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue comment"
}

@test "retry-runnerless-jobs: prints gh's error when the release pull request comment cannot be posted" {
  HEAD_BRANCH=release-please--branches--main COMMENT_FAILS=1 JOBS=$'Docs drift\x1fGitHub Actions 12\x1fubuntu-latest\x1f5\n' run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
  assert_output_has "Could not comment on #55 for run 7: HTTP 403: Resource not accessible"
}

# A release run is a tag push, so its branch is the tag.
release_env() {
  export WORKFLOW_NAME=release WORKFLOW_ID=99 HEAD_BRANCH=v1.2.0
}
failed_build='Build the runner linux-x64\x1fGitHub Actions 12\x1fubuntu-latest\x1f9\n'

@test "retry-runnerless-jobs: re-runs a release run whose macOS job never got a runner" {
  release_env
  JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: files an issue saying nothing was published when a release run stays red" {
  release_env
  RUN_ATTEMPT=3 JOBS="$runnerless_mac" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_called "issue create --repo owner/name --type Bug --title release: v1.2.0 run 7 is red --body-file "
  assert_file_has "$STUBS/issue-body.md" "v1.2.0 is not published"
  assert_file_has "$STUBS/issue-body.md" "- \`Rust binary darwin-arm64\`"
  assert_file_has "$STUBS/issue-body.md" "<!-- ci-failure: 7 -->"
}

@test "retry-runnerless-jobs: says a red release run left a pre-release" {
  release_env
  RELEASE_PRERELEASE=true JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/issue-body.md" "v1.2.0 is published as a pre-release"
}

@test "retry-runnerless-jobs: says a red release run's version is latest" {
  release_env
  RELEASE_PRERELEASE=false LATEST_TAG=v1.2.0 JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/issue-body.md" "v1.2.0 is published and marked Latest"
}

@test "retry-runnerless-jobs: says a red release run's version is published but not latest" {
  release_env
  RELEASE_PRERELEASE=false LATEST_TAG=v1.3.0 JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/issue-body.md" "v1.2.0 is published, but not marked Latest"
}

@test "retry-runnerless-jobs: still files the issue when the release cannot be read" {
  release_env
  RELEASE_ERROR=1 JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/issue-body.md" "could not be read"
}

@test "retry-runnerless-jobs: does not file a second issue for the same release run" {
  release_env
  ISSUES='[{"number":12,"body":"<!-- ci-failure: 7 -->"}]' JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue create"
}

@test "retry-runnerless-jobs: does not file an issue for a release dry run" {
  release_env
  HEAD_BRANCH=main JOBS="$failed_build" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue create"
}

@test "retry-runnerless-jobs: reads the workflow's grouped name as its short one" {
  WORKFLOW_ID=123 WORKFLOW_NAME="CI: Mutation tests" HEAD_BRANCH=main OPEN_ISSUES='[{"number":30,"title":"mutation: main run 5 is red"}]' \
    JOBS="$ran_and_failed" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "issue comment 30 --repo owner/name --body-file "
  refute_called "issue create"
}

outage_job='Features (Rust) linux-arm64\x1fGitHub Actions 3\x1fubuntu-24.04-arm\x1f10\x1ffailure\n'
collateral='bdd examples\x1fGitHub Actions 4\x1fubuntu-latest\x1f11\x1fcancelled\n'

@test "retry-runnerless-jobs: the release pull request comment names only the jobs that broke, not fail-fast's" {
  HEAD_BRANCH=release-please--branches--main JOBS="$collateral$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Not retrying: Features (Rust) linux-arm64 ran on a runner and failed."
  assert_file_has "$STUB_DIR/comment-body.md" "Features (Rust) linux-arm64"
  refute_file_has "$STUB_DIR/comment-body.md" "bdd examples"
}

@test "retry-runnerless-jobs: re-runs once a run that failed on an outage, and reports nothing yet" {
  HEAD_BRANCH=main VERDICT=outage JOBS="$collateral$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  assert_called "ci-outage classify 7 1"
  assert_called "gh api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs"
  refute_called "issue create"
}

@test "retry-runnerless-jobs: re-runs a transient failure once" {
  VERDICT=transient JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  assert_called "rerun-failed-jobs"
}

@test "retry-runnerless-jobs: after the retry an outage gets the comment, not another retry" {
  RUN_ATTEMPT=2 VERDICT=outage JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "rerun-failed-jobs"
  assert_called "ci-outage comment abc"
}

@test "retry-runnerless-jobs: a transient failure that stays gets no outage comment" {
  RUN_ATTEMPT=2 VERDICT=transient JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  refute_called "ci-outage comment"
}

@test "retry-runnerless-jobs: the outage comment replaces the release pull request comment" {
  HEAD_BRANCH=release-please--branches--main RUN_ATTEMPT=2 VERDICT=outage JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  assert_called "ci-outage comment abc"
  refute_called "issues/55/comments -F"
}

@test "retry-runnerless-jobs: an outage that stays on main is still filed" {
  HEAD_BRANCH=main RUN_ATTEMPT=2 VERDICT=outage JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  assert_called "issue create"
}

@test "retry-runnerless-jobs: fails when the outage comment cannot be written" {
  RUN_ATTEMPT=2 VERDICT=outage COMMENT_BROKEN=1 JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 1 ]
}

@test "retry-runnerless-jobs: never re-runs a release run for an outage" {
  WORKFLOW_NAME="Release: Publish" HEAD_BRANCH=v1.2.0 VERDICT=outage JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  refute_called "rerun-failed-jobs"
  refute_called "ci-outage"
}

@test "retry-runnerless-jobs: a check workflow is retried for an outage but files nothing when it stays red" {
  WORKFLOW_NAME="Scan: Analysis" HEAD_BRANCH=main RUN_ATTEMPT=2 VERDICT=other JOBS="$outage_job" run bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -eq 0 ]
  refute_called "issue create"
}
