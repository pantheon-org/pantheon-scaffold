#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# check-pr-issue.sh decides whether a pull request description names an issue. The workflow pr-issue.yml runs it as the required check
# `Pull Request Issue` (.github/rulesets/protect-main.json), so it is the gate that makes "no pull request without an issue" true.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
}

# body <text>: set PR_BODY to its one argument, which may hold newlines.
body() { export PR_BODY="$1"; }

@test "check-pr-issue: a closing keyword names the issue" {
  export PR_NUMBER=300
  body "Fixes the crash

Closes #12"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "issue(s): 12"
}

@test "check-pr-issue: Refs is accepted for a pull request that is one part of an issue" {
  export PR_NUMBER=300
  body "One part of the work

Refs #12"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "issue(s): 12"
}

@test "check-pr-issue: every closing keyword and its inflections are accepted" {
  export PR_NUMBER=300
  for keyword in close closes closed fix fixes fixed resolve resolves resolved "Refs" "ref:" "Fixes:"; do
    body "$keyword #7"
    run bash "$SCRIPTS/check-pr-issue.sh"
    [ "$status" -eq 0 ] || {
      echo "$keyword was rejected" >&2
      return 1
    }
  done
}

@test "check-pr-issue: a reference to another repository is accepted" {
  export PR_NUMBER=300
  body "Fixes pantheon-org/other#9"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "issue(s): 9"
}

@test "check-pr-issue: no reference fails and says what to add" {
  export PR_NUMBER=300
  body "## What

A change with no issue named."
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "names no issue"
  assert_output_has "Closes #123"
  assert_output_has "no-issue-needed"
}

@test "check-pr-issue: the template's commented example does not count" {
  export PR_NUMBER=300
  body "## What

<!--
Evidence and caveats.
Closes #1
-->

Refs #"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "names no issue"
}

@test "check-pr-issue: a comment that opens and closes on different lines is ignored whole" {
  export PR_NUMBER=300
  body "<!-- start
Closes #5
--> and nothing after the comment"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
}

@test "check-pr-issue: a pull request that names only itself fails, and says why" {
  export PR_NUMBER=312
  body "Closes #312"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "names only #312"
}

@test "check-pr-issue: a bot's pull request is exempt" {
  export PR_NUMBER=300 PR_AUTHOR_TYPE=Bot
  body ""
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "an app opened this pull request"
}

@test "check-pr-issue: the no-issue-needed label is exempt" {
  export PR_NUMBER=300 NO_ISSUE_NEEDED_LABEL=true
  body ""
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "carries the no-issue-needed label"
}

@test "check-pr-issue: exits 2 when the number is missing or not a number" {
  unset PR_NUMBER
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 2 ]

  export PR_NUMBER="twelve"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 2 ]
}
