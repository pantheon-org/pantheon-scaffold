#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# check-pr-issue.sh decides whether a pull request description names an issue. The workflow pr-issue.yml runs it as the required check
# `Pull Request Issue` (.github/rulesets/protect-main.json), so it is the gate that makes "no pull request without an issue" true.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export REPO=owner/name
  unset PR_ISSUE_REFS_MODE
  # The issue type `gh api repos/REPO/issues/N` reports, by number: 7 and 20 are Features, 10 a Task, 30 has no type (a personal
  # account, or a number that is a pull request), 40 does not exist, 41 was deleted, and 50 meets a network error.
  stub gh '
    case "$2" in
      */issues/7 | */issues/20) echo Feature ;;
      */issues/10) echo Task ;;
      */issues/30) echo "" ;;
      */issues/40) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;
      */issues/41) echo "gh: Gone (HTTP 410)" >&2; exit 1 ;;
      */issues/50) echo "error connecting to api.github.com" >&2; exit 1 ;;
      *) echo "unexpected gh call: $*" >&2; exit 99 ;;
    esac'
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

@test "check-pr-issue: Refs to a Feature is accepted, because a Feature is finished by several pull requests" {
  export PR_NUMBER=300
  body "One part of the work

Refs #20"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "issue(s): 20"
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
  assert_output_has "one part of a Feature"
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

@test "check-pr-issue: Refs to a Task fails by default and says to write Closes or a Remaining: line" {
  export PR_NUMBER=300
  body "Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "::error title=Refs on a Task::"
  assert_output_has "Closes #10"
  assert_output_has "Remaining:"
  assert_called "gh api repos/owner/name/issues/10"
}

@test "check-pr-issue: PR_ISSUE_REFS_MODE=enforce fails Refs to a Task, as the unset default does" {
  export PR_NUMBER=300 PR_ISSUE_REFS_MODE=enforce
  body "Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "::error title=Refs on a Task::"
}

@test "check-pr-issue: PR_ISSUE_REFS_MODE=warn reports Refs to a Task as a warning and passes" {
  export PR_NUMBER=300 PR_ISSUE_REFS_MODE=warn
  body "Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Refs on a Task::"
  assert_output_has "Closes #10"
}

@test "check-pr-issue: PR_ISSUE_REFS_MODE=off makes no lookup" {
  export PR_NUMBER=300 PR_ISSUE_REFS_MODE=off
  body "Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  refute_called "gh"
}

@test "check-pr-issue: an unknown PR_ISSUE_REFS_MODE exits 2" {
  export PR_NUMBER=300 PR_ISSUE_REFS_MODE=strict
  body "Closes #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 2 ]
  assert_output_has "PR_ISSUE_REFS_MODE must be enforce, warn or off"
}

@test "check-pr-issue: a non-empty Remaining: line lets Refs to a Task pass without a lookup" {
  export PR_NUMBER=300
  body "## Notes

Remaining: the docs criterion, in a later pull request

Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  refute_called "gh"
}

@test "check-pr-issue: an empty Remaining: line does not count" {
  export PR_NUMBER=300
  body "Remaining:

Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "Refs on a Task"
}

@test "check-pr-issue: a Remaining: line inside a comment does not count" {
  export PR_NUMBER=300
  body "<!-- Remaining: the criteria still open -->

Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
}

@test "check-pr-issue: Closes makes no lookup" {
  export PR_NUMBER=300
  body "Closes #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  refute_called "gh"
}

@test "check-pr-issue: a number named by Closes and by Refs counts as closing" {
  export PR_NUMBER=300
  body "Closes #10

Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  refute_called "gh"
}

@test "check-pr-issue: Refs to an issue with no type warns and passes" {
  export PR_NUMBER=300
  body "Refs #30"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Issue type unknown::"
  assert_output_has "#30"
}

@test "check-pr-issue: Refs to an issue that does not exist fails" {
  export PR_NUMBER=300 PR_ISSUE_REFS_MODE=warn
  body "Refs #40"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "issue #40 does not exist"
}

@test "check-pr-issue: Refs to a deleted issue fails as one that does not exist" {
  export PR_NUMBER=300
  body "Refs #41"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_output_has "issue #41 does not exist"
}

@test "check-pr-issue: a lookup that fails for another reason exits 2" {
  export PR_NUMBER=300
  body "Refs #50"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 2 ]
  assert_output_has "could not read issue #50"
}

@test "check-pr-issue: Refs to another repository's issue is skipped with a notice" {
  export PR_NUMBER=300
  body "Refs pantheon-org/other#10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::notice::"
  assert_output_has "pantheon-org/other#10"
  refute_called "gh"
}

@test "check-pr-issue: every Refs must pass, so one Task among Features fails" {
  export PR_NUMBER=300
  body "Refs #20
Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 1 ]
  assert_called "issues/20"
  assert_called "issues/10"
}

@test "check-pr-issue: a Refs lookup needs REPO" {
  export PR_NUMBER=300
  unset REPO
  body "Refs #10"
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 2 ]
  assert_output_has "REPO is not set"
}

@test "check-pr-issue: at most ten Refs are looked up" {
  export PR_NUMBER=300
  body "Refs #7 Refs #20 Refs #107 Refs #120 Refs #207 Refs #220 Refs #307 Refs #320 Refs #407 Refs #420 Refs #507"
  stub gh 'echo Feature'
  run bash "$SCRIPTS/check-pr-issue.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -c '^gh ' "$CALLS_LOG")" -eq 10 ]
  assert_output_has "#507 was not looked up"
}
