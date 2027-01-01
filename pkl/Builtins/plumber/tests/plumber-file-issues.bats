#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export GITHUB_REPOSITORY=owner/name
  unset RUN_URL GITHUB_SERVER_URL
  # A gh that lists $STUB_DIR/issues.json and keeps the body it is given in $STUB_DIR/body.
  # LIST_FAILS and CREATE_FAILS make that call fail.
  stub gh '
keep() { while [ $# -gt 0 ]; do [ "$1" != --body-file ] || cp "$2" "$STUB_DIR/body"; shift; done; }
case "$1 $2" in
  "issue list")
    [ -z "$LIST_FAILS" ] || exit 1
    if [ -f "$STUB_DIR/issues.json" ]; then cat "$STUB_DIR/issues.json"; else echo "[]"; fi ;;
  "issue create")
    [ -z "$CREATE_FAILS" ] || exit 1
    keep "$@"
    echo "https://github.com/owner/name/issues/11" ;;
  "issue view") if [ -f "$STUB_DIR/view-body" ]; then cat "$STUB_DIR/view-body"; else cat "$STUB_DIR/body"; fi ;;
  "issue edit") keep "$@" ;;
  "issue close") ;;
  *) exit 99 ;;
esac'
}

# report <high> <codeLosses JSON>: a Plumber results.json.
report() {
  jq -nc --argjson h "$1" --argjson l "$2" \
    '{plumberScore:{counts:{critical:0,high:$h,medium:0,low:0},codeLosses:$l}}' > results.json
}
one_finding() { report 1 '[{"severity":"high","code":"A-1","count":1}]'; }

file_issues() { run bash "$SCRIPTS/plumber-file-issues.sh" results.json; }

# existing <state> <body> [login]: the one issue `gh issue list` returns.
existing() {
  jq -nc --arg s "$1" --arg b "$2" --arg l "${3:-github-actions}" \
    '[{number:5,title:"Plumber findings (High, Medium, Low)",state:$s,body:$b,author:{login:$l,is_bot:($l=="github-actions")}}]' \
    > "$STUB_DIR/issues.json"
}

# fingerprint: the one the script writes for `one_finding`.
fingerprint() { printf 'high A-1\n' | sha256sum | cut -c1-16; }

@test "plumber-file-issues: files an issue with the findings and a fingerprint, and checks the stored body" {
  one_finding
  file_issues
  [ "$status" -eq 0 ]
  assert_called "gh issue create --repo owner/name --title Plumber findings (High, Medium, Low)"
  assert_file_has "$STUB_DIR/body" '| High | `A-1` | 1 |'
  assert_file_has "$STUB_DIR/body" "<!-- plumber-findings: $(fingerprint) -->"
  assert_output_has "Checked #11: the stored body matches what was sent."
}

@test "plumber-file-issues: refreshes the open issue when the findings changed" {
  one_finding
  existing OPEN "old <!-- plumber-findings: 0000 -->"
  file_issues
  [ "$status" -eq 0 ]
  assert_called "gh issue edit 5"
  refute_called "gh issue create"
}

@test "plumber-file-issues: leaves an issue a person closed while the controls are the same" {
  one_finding
  existing CLOSED "<!-- plumber-findings: $(fingerprint) -->"
  file_issues
  [ "$status" -eq 0 ]
  assert_output_has "#5 was closed by a person"
  refute_called "gh issue create"
}

@test "plumber-file-issues: files a new issue when the controls differ from the closed one" {
  one_finding
  existing CLOSED "<!-- plumber-findings: none -->"
  file_issues
  [ "$status" -eq 0 ]
  assert_called "gh issue create"
}

@test "plumber-file-issues: does not adopt an issue a person wrote with the same title and marker" {
  one_finding
  existing OPEN "<!-- plumber-findings: 0000 -->" somebody
  file_issues
  [ "$status" -eq 0 ]
  assert_called "gh issue create"
  refute_called "gh issue edit"
}

@test "plumber-file-issues: marks and closes the open issue when no finding is left" {
  report 0 '[]'
  existing OPEN "<!-- plumber-findings: $(fingerprint) -->"
  file_issues
  [ "$status" -eq 0 ]
  assert_file_has "$STUB_DIR/body" "<!-- plumber-findings: none -->"
  assert_called "gh issue close 5"
}

@test "plumber-file-issues: an unreadable report changes nothing" {
  echo "not json" > results.json
  file_issues
  [ "$status" -eq 0 ]
  assert_output_has "no issue filed or closed"
  refute_called "gh "
}

@test "plumber-file-issues: fails when the issues cannot be listed or created" {
  one_finding
  LIST_FAILS=1 file_issues
  [ "$status" -eq 1 ]
  refute_called "gh issue create"
  CREATE_FAILS=1 file_issues
  [ "$status" -eq 1 ]
  assert_output_has "::warning::Could not file the issue."
}

@test "plumber-file-issues: warns and fails the step when the stored body differs" {
  one_finding
  echo "something else" > "$STUB_DIR/view-body"
  file_issues
  [ "$status" -eq 1 ]
  assert_output_has "does not match what was sent"
}

@test "plumber-file-issues: without a report argument it says how to use it" {
  run bash "$SCRIPTS/plumber-file-issues.sh"
  [ "$status" -eq 2 ]
  assert_output_has "usage:"
}
