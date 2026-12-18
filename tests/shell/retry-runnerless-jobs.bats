#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  export RUN_ID=7 RUN_ATTEMPT=1 HEAD_BRANCH=feature
  # JOBS: the lines, fields joined by the unit separator, (name, runner, labels, step count) gh prints for the failed jobs of the attempt.
  # LATEST: the id of the newest ci run on the branch. RERUN_FAILS: the re-run call fails.
  # ISSUES: the open and closed issues gh lists; ISSUE_FAILS: creating the issue fails.
  export JOBS="" LATEST=7 RERUN_FAILS="" ISSUES="[]" ISSUE_FAILS=""
  export RUN_URL="https://github.com/owner/name/actions/runs/7"
  stub gh '
case "$*" in
  "api repos/owner/name/actions/runs/7/attempts/"*"/jobs?per_page=100 --jq "*) printf "%b" "$JOBS" ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?branch=$HEAD_BRANCH&per_page=1 --jq "*) echo "$LATEST" ;;
  "api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs") [ -z "$RERUN_FAILS" ] || exit 1 ;;
  "issue list --repo owner/name --state all --limit 500 --json number,body") printf "%s\n" "$ISSUES" ;;
  "issue create --repo owner/name "*)
    printf "%s\n" "$*" >> "$STUB_DIR/issue-create-args"
    while [ "$#" -gt 0 ]; do
      if [ "$1" = "--body-file" ]; then cp "$2" "$STUB_DIR/issue-body.md"; fi
      shift
    done
    [ -z "$ISSUE_FAILS" ] || exit 1
    echo "https://github.com/owner/name/issues/42" ;;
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
