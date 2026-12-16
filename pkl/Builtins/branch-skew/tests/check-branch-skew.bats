#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# check-branch-skew.sh is the hk pre-push step that refuses a push when origin/main changed a file the branch also changes: the hook
# tests the branch alone, CI tests the branch merged with main. Each test pushes to a bare "origin" on disk, never to a URL.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  git init -q --bare -b main "$WORK/origin.git"
  new_repo "$WORK/repo"
  write_file shared.txt "base"
  write_file main-only.txt "base"
  commit_all "base"
  git remote add origin "$WORK/origin.git"
  git push -q origin main
  git checkout -q -b feat/344-branch-skew
}

# advance_main <file> <text>: a commit on origin/main, made from a second clone, that writes <text> to <file>.
advance_main() {
  git clone -q "$WORK/origin.git" "$WORK/other"
  (
    cd "$WORK/other" || exit 1
    write_file "$1" "$2"
    git add -A
    git commit -q -m "main moves"
    git push -q origin main
  )
}

check() { run bash "$SCRIPTS/check-branch-skew.sh"; }

@test "check-branch-skew: main and the branch changed the same file fails and names it with the merge command" {
  write_file shared.txt "branch"
  commit_all "branch edit"
  advance_main shared.txt "main"
  check
  [ "$status" -eq 1 ]
  assert_output_has "shared.txt"
  assert_output_has "git merge origin/main"
}

@test "check-branch-skew: main moved on a file the branch did not touch passes" {
  write_file shared.txt "branch"
  commit_all "branch edit"
  advance_main main-only.txt "main"
  check
  [ "$status" -eq 0 ]
  assert_output_has "touched no file"
}

@test "check-branch-skew: a branch that already contains origin/main passes" {
  advance_main shared.txt "main"
  git pull -q --no-rebase origin main
  write_file shared.txt "branch"
  commit_all "branch edit"
  check
  [ "$status" -eq 0 ]
  assert_output_has "already contains origin/main"
}

@test "check-branch-skew: after merging origin/main the push is allowed" {
  write_file shared.txt "branch"
  commit_all "branch edit"
  advance_main shared.txt "main"
  check
  [ "$status" -eq 1 ]
  git fetch -q origin main
  git merge -q -X ours --no-edit origin/main
  check
  [ "$status" -eq 0 ]
}

@test "check-branch-skew: a rename on main counts under its old path" {
  write_file shared.txt "branch"
  commit_all "branch edit"
  git clone -q "$WORK/origin.git" "$WORK/other"
  (
    cd "$WORK/other" || exit 1
    git mv shared.txt renamed.txt
    git commit -q -m "rename"
    git push -q origin main
  )
  check
  [ "$status" -eq 1 ]
  assert_output_has "shared.txt"
}

@test "check-branch-skew: no origin remote, or an unreachable one, skips" {
  git remote remove origin
  check
  [ "$status" -eq 0 ]
  assert_output_has "could not fetch"
  git remote add origin "$WORK/missing.git"
  check
  [ "$status" -eq 0 ]
  assert_output_has "could not fetch"
}

@test "check-branch-skew: main, master and a detached HEAD are exempt" {
  for branch in main master HEAD; do
    BRANCH="$branch" run bash "$SCRIPTS/check-branch-skew.sh"
    [ "$status" -eq 0 ]
    assert_output_has "nothing to compare"
  done
}
