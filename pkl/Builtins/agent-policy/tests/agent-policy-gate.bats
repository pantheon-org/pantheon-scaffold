#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031

# A bare `origin` holds the pull request's head under refs/pull/7/head, and the job's clone holds only the base, as on a runner.
setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo "$WORK/author"
  write_file .scaffold/agent-policy.conf $'label ok-label\npath .github/*'
  commit_all base
  export BASE_SHA
  BASE_SHA=$(git rev-parse HEAD)
  git clone -q --bare . "$WORK/origin.git"
  git clone -q "$WORK/origin.git" "$WORK/job"
  export REPO=owner/name PR_NUMBER=7 PR_AUTHOR_TYPE=User ACTION=opened
  : >"$BATS_TEST_TMPDIR/labels"
  : >"$BATS_TEST_TMPDIR/authors"
  stub gh '
    case "$*" in
      *"-X DELETE"*) : ;;
      *"/labels"*) cat "$BATS_TEST_TMPDIR/labels" ;;
      *"/commits"*) cat "$BATS_TEST_TMPDIR/authors" ;;
      *) exit 99 ;;
    esac'
}

# push <path> <text>: a commit on the pull request's branch; HEAD_SHA is the new head and BEFORE_SHA the one it replaced.
push() {
  cd "$WORK/author" || return 1
  export BEFORE_SHA="${HEAD_SHA:-}"
  write_file "$1" "$2"
  commit_all "$1"
  export HEAD_SHA
  HEAD_SHA=$(git rev-parse HEAD)
  git push -q -f "$WORK/origin.git" HEAD:refs/pull/7/head
}

gate() {
  cd "$WORK/job" || return 1
  run bash "$SCRIPTS/agent-policy-gate.sh"
}

@test "agent-policy-gate: a clean diff passes without a label" {
  push src/a.rs 'fn a() {}'
  gate
  [ "$status" -eq 0 ]
  assert_output_has "Nothing flagged."
}

@test "agent-policy-gate: a flagged diff fails and names the policy's label" {
  push .github/a.yml x
  gate
  [ "$status" -eq 1 ]
  assert_output_has "add the ok-label label"
  assert_file_has "$GITHUB_STEP_SUMMARY" 'add the `ok-label` label'
  assert_file_has "$GITHUB_STEP_SUMMARY" "flag path .github/a.yml"
}

@test "agent-policy-gate: a flagged diff passes with the label" {
  push .github/a.yml x
  echo ok-label >"$BATS_TEST_TMPDIR/labels"
  export ACTION=labeled
  gate
  [ "$status" -eq 0 ]
  refute_called "-X DELETE"
}

@test "agent-policy-gate: a push that changes the diff removes the label" {
  push .github/a.yml x
  push .github/a.yml y
  echo ok-label >"$BATS_TEST_TMPDIR/labels"
  export ACTION=synchronize
  gate
  [ "$status" -eq 1 ]
  assert_called "-X DELETE repos/owner/name/issues/7/labels/ok-label"
}

@test "agent-policy-gate: a rebase that leaves the changes as they were keeps the label" {
  push .github/a.yml x
  export BEFORE_SHA="$HEAD_SHA"
  git commit -q --amend -m reworded
  HEAD_SHA=$(git rev-parse HEAD)
  git push -q -f "$WORK/origin.git" HEAD:refs/pull/7/head
  echo ok-label >"$BATS_TEST_TMPDIR/labels"
  export ACTION=synchronize
  gate
  [ "$status" -eq 0 ]
  refute_called "-X DELETE"
}

@test "agent-policy-gate: a push whose old head cannot be read removes the label" {
  push .github/a.yml x
  export BEFORE_SHA=0000000000000000000000000000000000000001 ACTION=synchronize
  echo ok-label >"$BATS_TEST_TMPDIR/labels"
  gate
  [ "$status" -eq 1 ]
  assert_called "-X DELETE"
}

@test "agent-policy-gate: a changed base removes the label" {
  push .github/a.yml x
  echo ok-label >"$BATS_TEST_TMPDIR/labels"
  export ACTION=edited BASE_CHANGED=release
  gate
  [ "$status" -eq 1 ]
  assert_called "-X DELETE"
}

@test "agent-policy-gate: an app's pull request with only app commits is exempt" {
  push .github/a.yml x
  export PR_AUTHOR_TYPE=Bot
  printf 'Bot\nBot\n' >"$BATS_TEST_TMPDIR/authors"
  gate
  [ "$status" -eq 0 ]
  assert_output_has "exempt"
}

@test "agent-policy-gate: a person's commit on an app's pull request is checked" {
  push .github/a.yml x
  export PR_AUTHOR_TYPE=Bot
  printf 'Bot\nUser\n' >"$BATS_TEST_TMPDIR/authors"
  gate
  [ "$status" -eq 1 ]
}

@test "agent-policy-gate: the policy is the base's, whatever the pull request says" {
  push .scaffold/agent-policy.conf 'label ok-label'
  push .github/a.yml x
  gate
  [ "$status" -eq 1 ]
  assert_output_has "flag path .github/a.yml"
}

@test "agent-policy-gate: fails with no policy on the base" {
  push src/a.rs 'fn a() {}'
  cd "$WORK/job" && rm .scaffold/agent-policy.conf
  gate
  [ "$status" -eq 1 ]
  assert_output_has "no policy file"
}
