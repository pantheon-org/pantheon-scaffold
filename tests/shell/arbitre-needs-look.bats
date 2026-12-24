#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  cd "$BATS_TEST_TMPDIR" || return 1
  export GH_REPO=org/repo PR_NUMBER=5 GITHUB_OUTPUT="$BATS_TEST_TMPDIR/out"
  : > out
  stub gh 'printf "%s\n" .github/workflows/new.yml README.md'
}

@test "arbitre needs a look: a finding on a changed file" {
  echo '::warning file=.github/workflows/new.yml,line=16,title=concurrency-limits::no concurrency' > report
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -eq 0 ]
  grep -qx 'needs_look=true' out
}

@test "arbitre needs a look: not for findings on files the pull request leaves alone" {
  echo '::warning file=.github/workflows/old.yml,line=1::x' > report
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -eq 0 ]
  [ ! -s out ]
}

@test "arbitre needs a look: a clean report asks for no file list" {
  : > report
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -eq 0 ]
  refute_called "gh api"
  [ ! -s out ]
}

@test "arbitre needs a look: fails when the file list cannot be read" {
  echo '::warning file=a.yml,line=1::x' > report
  stub gh 'exit 1'
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -ne 0 ]
}
