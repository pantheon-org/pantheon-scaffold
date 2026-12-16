#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# check-branch-issue.sh is the local half of "no pull request without an issue": the hk pre-push hook runs it, so the issue number is in
# the branch before the code is pushed. The workflow pr-issue.yml is the other half, on the description.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
}

# check <branch>: run the script as the hook does, with BRANCH set instead of a real checkout.
check() { BRANCH="$1" run bash "$SCRIPTS/check-branch-issue.sh"; }

@test "check-branch-issue: a branch that names the issue is accepted" {
  check "feat/312-require-an-issue"
  [ "$status" -eq 0 ]
  assert_output_has "names an issue"
}

@test "check-branch-issue: every commit type is accepted" {
  types="$(grep -v -e '^[[:space:]]*#' -e '^[[:space:]]*$' "$REPO_ROOT/.github/commit-types.txt")"
  [ -n "$types" ]
  for type in $types; do
    check "$type/7-add-a-thing"
    [ "$status" -eq 0 ] || {
      echo "$type was rejected" >&2
      return 1
    }
  done
}

@test "check-branch-issue: a branch without an issue fails and names the rename command" {
  check "require-an-issue"
  [ "$status" -eq 1 ]
  assert_output_has "does not name the issue"
  assert_output_has "git branch --move"
}

@test "check-branch-issue: an unknown type is rejected" {
  check "feature/7-add-a-thing"
  [ "$status" -eq 1 ]
}

@test "check-branch-issue: a type and an issue with no slug is rejected" {
  check "feat/312-"
  [ "$status" -eq 1 ]
}

@test "check-branch-issue: main, master and a detached HEAD are exempt" {
  for branch in main master HEAD; do
    check "$branch"
    [ "$status" -eq 0 ]
  done
}

@test "check-branch-issue: the bots' branches are exempt" {
  for branch in "dependabot/cargo/serde-1.0" "renovate/actions-minor-patch" "release-please--branches--main"; do
    check "$branch"
    [ "$status" -eq 0 ] || {
      echo "$branch was rejected" >&2
      return 1
    }
  done
}

@test "check-branch-issue: without BRANCH it reads the current branch of a repository" {
  new_repo
  git checkout -q -b "fix/44-read-the-branch"
  run bash "$SCRIPTS/check-branch-issue.sh"
  [ "$status" -eq 0 ]

  git checkout -q -b "no-issue-here"
  run bash "$SCRIPTS/check-branch-issue.sh"
  [ "$status" -eq 1 ]
}

@test "check-branch-issue: a detached HEAD is exempt, because the description check is the gate there" {
  new_repo
  git checkout -q --detach
  run bash "$SCRIPTS/check-branch-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "detached HEAD"
}

@test "check-branch-issue: outside a repository it exits 2" {
  run bash "$SCRIPTS/check-branch-issue.sh"
  [ "$status" -eq 2 ]
}
