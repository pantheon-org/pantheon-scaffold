#!/usr/bin/env bats
# shellcheck disable=SC2016

# coderabbit-access-issue.sh files one issue when CodeRabbit still comments in a repository that moved to PR-Agent. `gh` is a stand-in: the
# answers are files in $WORK, and a name in $FAILS (comments, config, list, pull, create, type) makes that call fail.

TITLE="chore(review): remove the CodeRabbit app's access to this repository"

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PR_NUMBER=7 PRIORITY_FIELD_ID=1 EFFORT_FIELD_ID=2 FAILS="" HAS_CONFIG="" HAS_LABEL=""
  comments_by 'coderabbitai[bot]' 'github-actions[bot]'
  echo '[]' > "$WORK/issues.json"
  stub gh '
    fails() { case " $FAILS " in *" $1 "*) echo "gh: Server Error (HTTP 502)" >&2; exit 1 ;; esac; }
    query=""; prev=""
    for arg in "$@"; do [ "$prev" != -q ] || query="$arg"; prev="$arg"; done
    case "$*" in
      "issue list"*) fails list; jq -r "$query" "$WORK/issues.json" ;;
      "issue create"*)
        fails create
        case "$*" in *--type*) fails type ;; esac
        cp "${@: -1}" "$WORK/body"
        echo "https://github.com/owner/name/issues/9" ;;
      "api graphql"*) echo "status refused" >&2; exit 1 ;;
      *issue-field-values*) cat >> "$WORK/fields" ;;
      */issues/7/comments*) fails comments; jq -r "$query" "$WORK/comments.json" ;;
      *contents/.coderabbit.yaml*) fails config; [ -n "$HAS_CONFIG" ] || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; } ;;
      */labels/needs-human*) [ -n "$HAS_LABEL" ] || { echo "gh: Not Found (HTTP 404)" >&2; exit 1; } ;;
      */pulls/7*) fails pull; echo "2026-12-29T12:00:00Z" ;;
      *) echo "unexpected gh call: $*" >&2; exit 99 ;;
    esac
  '
}

# comments_by <login>...: the pull request has one comment of each of these users.
comments_by() { printf '%s\n' "$@" | jq -R '{user: {login: .}}' | jq -s . > "$WORK/comments.json"; }

# known_issue <state> <reason> <closed at>: the repository has the issue already.
known_issue() {
  jq -n --arg t "$TITLE" --arg s "$1" --arg r "$2" --arg c "$3" \
    '[{number: 3, title: $t, state: $s, stateReason: $r, closedAt: (if $c == "" then null else $c end)}]' > "$WORK/issues.json"
}

check_access() { run bash "$SCRIPTS/coderabbit-access-issue.sh"; }

files_nothing() {
  [ "$status" -eq 0 ]
  refute_called "gh issue create"
}

@test "coderabbit-access-issue: CodeRabbit still comments, so one Task is filed with the steps and the documentation" {
  check_access
  [ "$status" -eq 0 ]
  assert_called "gh issue create --repo owner/name --title $TITLE --type Task"
  refute_called "--label"
  assert_file_has "$WORK/body" "commented on #7"
  assert_file_has "$WORK/body" "1. Open https://github.com/owner/name"
  assert_file_has "$WORK/body" "To check it worked"
  assert_file_has "$WORK/body" "To undo it"
  assert_file_has "$WORK/body" "https://docs.github.com/en/apps/using-github-apps/reviewing-and-modifying-installed-github-apps#modifying-repository-access"
  assert_output_has "Filed issue https://github.com/owner/name/issues/9."
}

@test "coderabbit-access-issue: the issue has the sections and the fields the backlog check asks for" {
  check_access
  assert_file_has "$WORK/body" "## Consumer impact"
  assert_file_has "$WORK/body" "## Acceptance criteria"
  assert_file_has "$WORK/body" "- [ ] "
  assert_file_has "$WORK/body" "## Conditions of satisfaction"
  assert_file_has "$WORK/fields" '"field_id":1,"value":"Medium"'
  assert_file_has "$WORK/fields" '"field_id":2,"value":"Low"'
  assert_called "gh api graphql"
}

@test "coderabbit-access-issue: the needs-human label is added where the repository has it" {
  export HAS_LABEL=1
  check_access
  assert_called "--label needs-human"
}

@test "coderabbit-access-issue: no comment of CodeRabbit files nothing" {
  comments_by 'github-actions[bot]' 'coderabbitai-fan'
  check_access
  files_nothing
  refute_called "gh issue list"
}

@test "coderabbit-access-issue: a default branch that still configures CodeRabbit files nothing" {
  export HAS_CONFIG=1
  check_access
  files_nothing
}

@test "coderabbit-access-issue: an open issue is not filed again" {
  known_issue OPEN "" ""
  check_access
  files_nothing
}

@test "coderabbit-access-issue: an issue closed as not planned, or as a duplicate, is not filed again" {
  known_issue CLOSED NOT_PLANNED 2026-12-01T00:00:00Z
  check_access
  files_nothing
  known_issue CLOSED DUPLICATE 2026-12-01T00:00:00Z
  check_access
  files_nothing
}

@test "coderabbit-access-issue: a pull request opened before the issue was completed files nothing" {
  known_issue CLOSED COMPLETED 2026-12-29T12:00:01Z
  check_access
  files_nothing
}

@test "coderabbit-access-issue: a pull request opened after the issue was completed files a new one" {
  known_issue CLOSED COMPLETED 2026-12-29T11:59:59Z
  check_access
  assert_called "gh issue create"
}

@test "coderabbit-access-issue: an issue with another title does not count" {
  known_issue OPEN "" ""
  jq '.[0].title += " and more"' "$WORK/issues.json" > "$WORK/other" && mv "$WORK/other" "$WORK/issues.json"
  check_access
  assert_called "gh issue create"
}

@test "coderabbit-access-issue: a failed read is a warning and files nothing" {
  known_issue CLOSED COMPLETED 2026-12-01T00:00:00Z
  local call
  for call in comments config list pull; do
    export FAILS="$call"
    check_access
    files_nothing
    assert_output_has "::warning::"
    assert_output_has "no issue was filed"
  done
}

@test "coderabbit-access-issue: a repository without the Task type gets the issue without a type" {
  export FAILS=type
  check_access
  [ "$status" -eq 0 ]
  assert_output_has "Filed issue https://github.com/owner/name/issues/9."
}

@test "coderabbit-access-issue: a refused issue is a warning and sets no field" {
  export FAILS=create
  check_access
  [ "$status" -eq 0 ]
  assert_output_has "::warning::"
  [ ! -e "$WORK/fields" ]
}
