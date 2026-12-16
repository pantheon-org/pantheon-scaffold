#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  # PRS: the numbers gh lists. BEHIND_<n>: what the compare API says for PR n ("fail" makes it error). REBASE_FAILS: PR numbers whose rebase fails. LIST_FAILS: gh pr list fails.
  export PRS="" REBASE_FAILS="" LIST_FAILS=""
  stub gh '
case "$1 $2" in
  "pr list") [ -z "$LIST_FAILS" ] || exit 1; for n in $PRS; do echo "$n"; done ;;
  "pr view") echo "branch-$3" ;;
  "api repos/owner/name/compare/main...branch-"*)
    n="${2##*branch-}"; var="BEHIND_$n"
    [ "${!var:-0}" != fail ] || exit 1
    echo "${!var:-0}" ;;
  "pr update-branch") case " $REBASE_FAILS " in *" $3 "*) exit 1 ;; esac ;;
esac'
}

@test "auto-rebase: says so and stops when there is no candidate pull request" {
  run bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No candidate PRs to rebase."
  assert_file_has "$GITHUB_STEP_SUMMARY" "No candidate PRs to rebase."
  refute_called "update-branch"
}

@test "auto-rebase: rebases only the pull requests that are behind main" {
  PRS="1 2" BEHIND_1=0 BEHIND_2=3 run bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1 (branch-1): up to date, skipping"
  assert_output_has "PR #2 (branch-2): rebased onto main (was behind by 3)"
  refute_called "gh pr update-branch 1"
  assert_called "gh pr update-branch 2 --rebase"
  assert_file_has "$GITHUB_STEP_SUMMARY" "### Auto-rebase results"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #2: rebased"
}

@test "auto-rebase: skips a pull request it cannot compare, and goes on to the next" {
  PRS="1 2" BEHIND_1=fail BEHIND_2=1 run bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1 (branch-1): could not compare, skipping"
  assert_called "gh pr update-branch 2 --rebase"
}

@test "auto-rebase: warns about a conflict and goes on to the next pull request" {
  PRS="1 2" BEHIND_1=2 BEHIND_2=2 REBASE_FAILS=1 run bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Auto-rebase failed::PR #1 could not be rebased"
  assert_called "gh pr update-branch 2 --rebase"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #1: conflict, needs manual rebase"
}

@test "auto-rebase: fails when GH_REPO is not set" {
  PRS=1 run env -u GH_REPO bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -ne 0 ]
}

@test "auto-rebase: fails when GITHUB_STEP_SUMMARY is not set" {
  run env -u GITHUB_STEP_SUMMARY bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -ne 0 ]
}

@test "auto-rebase: fails when the pull requests cannot be listed" {
  PRS=1 LIST_FAILS=1 run bash "$SCRIPTS/auto-rebase.sh"
  [ "$status" -ne 0 ]
  [[ "$output" != *"No candidate PRs to rebase."* ]]
  refute_called "update-branch"
}
