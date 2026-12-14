#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  export RUN_ID=7 RUN_ATTEMPT=1 HEAD_BRANCH=feature
  # JOBS: the lines, fields joined by the unit separator, (name, runner, labels, step count) gh prints for the failed jobs of the attempt.
  # LATEST: the id of the newest ci run on the branch. RERUN_FAILS: the re-run call fails.
  export JOBS="" LATEST=7 RERUN_FAILS=""
  stub gh '
case "$*" in
  "api repos/owner/name/actions/runs/7/attempts/"*"/jobs?per_page=100 --jq "*) printf "%b" "$JOBS" ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?branch=feature&per_page=1 --jq "*) echo "$LATEST" ;;
  "api -X POST repos/owner/name/actions/runs/7/rerun-failed-jobs") [ -z "$RERUN_FAILS" ] || exit 1 ;;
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

@test "retry-runnerless-jobs: fails when RUN_ID is not set" {
  run env -u RUN_ID bash "$SCRIPTS/retry-runnerless-jobs.sh"
  [ "$status" -ne 0 ]
}
