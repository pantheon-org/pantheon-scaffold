#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  # The release PR the stand-in gh lists; empty means there is none. NO_CHECKS: how many `gh pr checks` calls find no check yet.
  # CHECKS_EXIT: the exit of `gh pr checks --watch` (1 a failed check). The waits are 0 seconds so the tests do not sleep.
  export RELEASE_PR="" MERGE_EXIT=0 UPDATE_EXIT=0 NO_CHECKS=0 CHECKS_EXIT=0 CHECKS_WAIT_TRIES=3 CHECKS_INTERVAL=0
  stub gh '
case "$1 $2" in
  "pr list") printf "%s" "$RELEASE_PR" ;;
  "pr checks")
    n="$(cat "$STUB_DIR/checks-calls" 2> /dev/null || echo 0)"
    echo $((n + 1)) > "$STUB_DIR/checks-calls"
    if [ "$n" -lt "$NO_CHECKS" ]; then echo "no checks reported on the release branch" >&2; exit 1; fi
    case " $* " in *" --watch "*) exit "$CHECKS_EXIT" ;; esac ;;
  "pr update-branch") exit "$UPDATE_EXIT" ;;
  "pr merge") exit "$MERGE_EXIT" ;;
esac'
}

release_pr() { printf '{"number":7,"title":"chore: release","mergeStateStatus":"%s","isDraft":%s,"headRefName":"release-please--branches--main"}' "$1" "${2:-false}"; }

@test "release-automerge: squash-merges a mergeable release pull request" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Found release PR #7 (mergeStateStatus=CLEAN, draft=false)"
  assert_called "gh pr merge 7 --repo owner/name --squash --delete-branch"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: merged."
}

@test "release-automerge: matches the release branch by prefix" {
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called 'startswith("release-please--branches--main")'
}

@test "release-automerge: does nothing when there is no release pull request" {
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No open release PR found."
  refute_called "gh pr merge"
}

@test "release-automerge: skips a draft" {
  RELEASE_PR="$(release_pr CLEAN true)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #7 is a draft; skipping."
  refute_called "gh pr merge"
}

@test "release-automerge: rebases a branch that is behind, waits for the new checks, and merges" {
  RELEASE_PR="$(release_pr BEHIND)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr update-branch 7 --repo owner/name --rebase"
  assert_called "gh pr checks 7 --repo owner/name --watch --fail-fast --interval 0"
  assert_called "gh pr merge 7 --repo owner/name --squash --delete-branch"
  assert_file_has "$GITHUB_STEP_SUMMARY" "was BEHIND, rebased; waiting for the checks of the new head."
}

@test "release-automerge: waits for the rebased head's checks to be reported before it watches them" {
  RELEASE_PR="$(release_pr BEHIND)" NO_CHECKS=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
  # Two calls find nothing, the third finds the checks, the fourth watches them.
  [ "$(cat "$STUBS/checks-calls")" -eq 4 ]
}

@test "release-automerge: fails without merging when the rebase fails" {
  RELEASE_PR="$(release_pr BEHIND)" UPDATE_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Could not rebase PR #7"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: could not be rebased; not merged."
}

@test "release-automerge: merges a blocked pull request once its checks pass" {
  RELEASE_PR="$(release_pr BLOCKED)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: fails without merging when the pull request has conflicts" {
  RELEASE_PR="$(release_pr DIRTY)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has conflicts"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: has conflicts; not merged."
}

@test "release-automerge: fails when the merge fails" {
  RELEASE_PR="$(release_pr CLEAN)" MERGE_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  refute_file_has "$GITHUB_STEP_SUMMARY" "merged."
}

@test "release-automerge: fails when GH_REPO is not set" {
  unset GH_REPO
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
}

@test "release-automerge: waits for the checks to pass before it merges" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr checks 7 --repo owner/name --watch --fail-fast --interval 0"
  assert_called "gh pr merge 7"
  [ "$(grep -n "pr checks 7 --repo owner/name --watch" "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n "pr merge" "$CALLS_LOG" | cut -d: -f1)" ]
}

@test "release-automerge: waits for checks to be reported, then merges" {
  RELEASE_PR="$(release_pr CLEAN)" NO_CHECKS=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
  # Two calls find nothing, the third finds the checks, the fourth watches them.
  [ "$(cat "$STUBS/checks-calls")" -eq 4 ]
}

@test "release-automerge: fails without merging when a check fails" {
  RELEASE_PR="$(release_pr UNSTABLE)" CHECKS_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has a failing check"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: a check failed; not merged."
}

@test "release-automerge: fails without merging when no check is ever reported" {
  RELEASE_PR="$(release_pr CLEAN)" NO_CHECKS=99 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has no checks after 3 tries"
  refute_called "gh pr merge"
  [ "$(cat "$STUBS/checks-calls")" -eq 3 ]
}

@test "release-automerge: reads the checks with CHECKS_TOKEN when it is set" {
  stub gh '
case "$1 $2" in
  "pr list") printf "%s" "$RELEASE_PR" ;;
  "pr checks") echo "checks token: $GH_TOKEN" >> "$CALLS_LOG" ;;
esac'
  RELEASE_PR="$(release_pr CLEAN)" CHECKS_TOKEN=checks-token run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "checks token: checks-token"
  refute_called "checks token: test-token"
}
