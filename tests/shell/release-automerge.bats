#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  # The release PR the stand-in gh lists; empty means there is none.
  export RELEASE_PR="" MERGE_EXIT=0 UPDATE_EXIT=0
  stub gh '
case "$1 $2" in
  "pr list") printf "%s" "$RELEASE_PR" ;;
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

@test "release-automerge: rebases a branch that is behind and defers the merge" {
  RELEASE_PR="$(release_pr BEHIND)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr update-branch 7 --repo owner/name --rebase"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "was BEHIND, rebased; merge deferred to the next run."
}

@test "release-automerge: warns and still succeeds when the rebase fails" {
  RELEASE_PR="$(release_pr BEHIND)" UPDATE_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not rebase PR #7"
}

@test "release-automerge: skips a pull request that is blocked or dirty" {
  for state in BLOCKED DIRTY; do
    : > "$CALLS_LOG"
    RELEASE_PR="$(release_pr "$state")" run bash "$SCRIPTS/release-automerge.sh"
    [ "$status" -eq 0 ]
    assert_output_has "is not mergeable ($state); skipping."
    refute_called "gh pr merge"
  done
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
