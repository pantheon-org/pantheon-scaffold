#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  cd "$BATS_TEST_TMPDIR" || return 1
  export GH_REPO=org/repo PR_NUMBER=5 GITHUB_OUTPUT="$BATS_TEST_TMPDIR/out"
  : > out
  # new.yml gains lines 11 and 30 and loses one; big.yml changed but GitHub returns no diff; moved.yml was only renamed.
  cat > files.json <<'JSON'
[{"filename":".github/workflows/new.yml","changes":3,"patch":"@@ -10,3 +10,3 @@ jobs:\n a\n-b\n+c\n d\n@@ -28,2 +29,3 @@\n e\n+f\n g\n\\ No newline at end of file"},
 {"filename":".github/workflows/big.yml","changes":4000},
 {"filename":".github/workflows/moved.yml","changes":0}]
JSON
  stub gh 'cat "$BATS_TEST_TMPDIR/files.json"'
}

finding() { echo "::warning file=.github/workflows/$1,title=t::message" > report; }

needs_look() {
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -eq 0 ]
  grep -qx 'needs_look=true' out
}

nothing_to_look_at() {
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -eq 0 ]
  [ ! -s out ]
}

@test "arbitre needs a look: a finding on an added line" {
  finding 'new.yml,line=11'
  needs_look
}

@test "arbitre needs a look: a finding on an added line of a later hunk" {
  finding 'new.yml,line=30'
  needs_look
}

@test "arbitre needs a look: a finding that spans an added line" {
  finding 'new.yml,line=9,endLine=12'
  needs_look
}

@test "arbitre needs a look: not for a line the pull request leaves alone, even in a changed file" {
  finding 'new.yml,line=12,col=1'
  nothing_to_look_at
}

@test "arbitre needs a look: a finding with no line counts for a changed file" {
  finding 'new.yml'
  needs_look
}

@test "arbitre needs a look: a changed file with no diff counts as a whole" {
  finding 'big.yml,line=900'
  needs_look
}

@test "arbitre needs a look: not for a file that was only renamed" {
  finding 'moved.yml,line=1'
  nothing_to_look_at
}

@test "arbitre needs a look: not for findings on files the pull request leaves alone" {
  finding 'old.yml,line=11'
  nothing_to_look_at
}

@test "arbitre needs a look: a clean report asks for no file list" {
  : > report
  nothing_to_look_at
  refute_called "gh api"
}

@test "arbitre needs a look: fails when the file list cannot be read" {
  finding 'new.yml,line=11'
  stub gh 'exit 1'
  run bash "$SCRIPTS/arbitre-needs-look.sh" report
  [ "$status" -ne 0 ]
}
