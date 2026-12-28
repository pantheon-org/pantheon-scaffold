#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  # This repository renders the agnix scripts into its local action (options.localActions), not into .github/scripts/.
  SCRIPTS="$REPO_ROOT/.github/actions/agnix"
  export GITHUB_REPOSITORY=owner/name MODE=main TRACKED_FILE="$WORK/tracked.md"
  unset PR_NUMBER RUN_URL DRY_RUN
  # A gh that keeps what the script sends in $STUB_DIR:
  #   issues.json / issues-<n>.json  what the nth `issue list` returns (the last one, then `[]`, when there is no file for n)
  #   created-body, created-args     the body file and the arguments of the last `issue create`
  #   view-body                      what `issue view` returns instead of the created body
  #   edited-body                    the body file of the last `issue edit`
  #   api-args                       the arguments of each `api` call, which sets the issue type
  #   LIST_FAILS / CREATE_FAILS / TYPE_FAILS  set in the environment to make that call fail
  stub gh '
n=0; [ ! -f "$STUB_DIR/list-count" ] || n="$(cat "$STUB_DIR/list-count")"
case "$1 $2" in
  "issue list")
    [ -z "$LIST_FAILS" ] || exit 1
    n=$((n + 1)); echo "$n" > "$STUB_DIR/list-count"
    if [ -f "$STUB_DIR/issues-$n.json" ]; then cat "$STUB_DIR/issues-$n.json"
    elif [ -f "$STUB_DIR/issues.json" ]; then cat "$STUB_DIR/issues.json"
    else echo "[]"; fi ;;
  "issue create")
    [ -z "$CREATE_FAILS" ] || exit 1
    echo "$*" > "$STUB_DIR/created-args"
    while [ $# -gt 0 ]; do [ "$1" != --body-file ] || cp "$2" "$STUB_DIR/created-body"; shift; done
    next=11; [ ! -f "$STUB_DIR/next" ] || next="$(cat "$STUB_DIR/next")"
    echo $((next + 1)) > "$STUB_DIR/next"
    echo "https://github.com/owner/name/issues/$next" ;;
  "issue view") if [ -f "$STUB_DIR/view-body" ]; then cat "$STUB_DIR/view-body"; else cat "$STUB_DIR/created-body"; fi ;;
  "issue edit")
    while [ $# -gt 0 ]; do [ "$1" != --body-file ] || cp "$2" "$STUB_DIR/edited-body"; shift; done
    cp "$STUB_DIR/edited-body" "$STUB_DIR/created-body" ;;
  "issue close") ;;
  "api -X")
    echo "$*" >> "$STUB_DIR/api-args"
    [ -z "$TYPE_FAILS" ] || exit 1 ;;
esac'
}

# findings <file> <level|rule|file|line|message>...: an agnix.json that checked 4 files and holds the given findings.
findings() {
  local out="$1" d level rule path line message items=() errors=0
  shift
  for d in "$@"; do
    IFS='|' read -r level rule path line message <<<"$d"
    [ "$level" != error ] || errors=$((errors + 1))
    items+=("$(jq -nc --arg l "$level" --arg r "$rule" --arg f "$path" --argjson n "$line" --arg m "$message" '{level:$l,rule:$r,file:$f,line:$n,message:$m}')")
  done
  printf '{"files_checked":4,"summary":{"errors":%s},"diagnostics":[%s]}\n' "$errors" "$(IFS=,; echo "${items[*]}")" > "$out"
}

# open_issues <number|title|body>...: the open issues the stand-in gh lists.
open_issues() {
  local d number title body items=()
  for d in "$@"; do
    IFS='|' read -r number title body <<<"$d"
    items+=("$(jq -nc --argjson n "$number" --arg t "$title" --arg b "$body" '{number:$n,title:$t,body:$b}')")
  done
  printf '[%s]\n' "$(IFS=,; echo "${items[*]}")" > "$STUB_DIR/issues.json"
}

@test "agnix-file-issues: files one issue per error, typed Bug and with no label, with a marker and the lines, and tracks it" {
  findings a.json "error|AS-001|./docs/a.md|3|bad <b> thing @user" "error|AS-001|docs/a.md|9|again"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  grep -qF -- "--title agnix AS-001: docs/a.md" "$STUB_DIR/created-args"
  refute_file_has "$STUB_DIR/created-args" "--label"
  grep -qF -- "api -X PATCH repos/owner/name/issues/11 -f type=Bug" "$STUB_DIR/api-args"
  assert_file_has "$STUB_DIR/created-body" "<!-- agnix-finding: AS-001 docs/a.md -->"
  assert_file_has "$STUB_DIR/created-body" "- line 3: bad &lt;b&gt; thing &#64;user"
  assert_file_has "$STUB_DIR/created-body" "- line 9: again"
  assert_file_has "$STUB_DIR/created-body" "Found by the agnix check on \`main\`."
  assert_output_has "Checked #11: the stored body matches what was sent."
  [ "$(cat "$TRACKED_FILE")" = '- `AS-001` in `docs/a.md`: #11' ]
}

@test "agnix-file-issues: a pull request run names the pull request and the run in the issue" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  MODE=pr PR_NUMBER=7 RUN_URL=https://example.com/run/1 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_file_has "$STUB_DIR/created-body" "Found by the agnix check on #7 ([run](https://example.com/run/1))."
}

@test "agnix-file-issues: leaves an open issue alone, found by its marker, and tracks it" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  open_issues '5|something else|<!-- agnix-finding: AS-001 docs/a.md -->'
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  refute_called "gh issue create"
  [ "$(cat "$TRACKED_FILE")" = '- `AS-001` in `docs/a.md`: #5' ]
}

@test "agnix-file-issues: finds an issue that was filed by hand by its title, the lowest number first" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  open_issues '8|agnix AS-001: docs/a.md|' '6|agnix AS-001: docs/a.md|'
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  refute_called "gh issue create"
  [ "$(cat "$TRACKED_FILE")" = '- `AS-001` in `docs/a.md`: #6' ]
}

@test "agnix-file-issues: skips a finding whose rule or path is not plain" {
  findings a.json "error|AS-001|docs/a b.md|3|spaces" "error|lowercase|docs/a.md|3|rule"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Skipping a finding whose rule or path is not plain."
  refute_called "gh issue create"
}

@test "agnix-file-issues: DRY_RUN reports what it would do and changes nothing" {
  findings a.json "error|AS-001|docs/a.md|3|bad" "warning|AS-002|docs/b.md|1|meh"
  DRY_RUN=1 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_output_has "would create: agnix AS-001: docs/a.md"
  assert_output_has "would create: agnix warnings: AS-002"
  refute_called "gh issue create"
}

@test "agnix-file-issues: fails the step, not the pull request, when the stored body is not what was sent" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  echo "something else" > "$STUB_DIR/view-body"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 1 ]
  assert_output_has "::warning::The body stored on #11 does not match what was sent; check it by hand."
}

@test "agnix-file-issues: closes the issue it just filed when an overlapping run filed a lower-numbered one" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  open_issues '3|agnix AS-001: docs/a.md|<!-- agnix-finding: AS-001 docs/a.md -->' > /dev/null
  mv "$STUB_DIR/issues.json" "$STUB_DIR/issues-2.json"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_called "gh issue close 11 --repo owner/name --comment Duplicate of #3"
  [ "$(cat "$TRACKED_FILE")" = '- `AS-001` in `docs/a.md`: #3' ]
}

@test "agnix-file-issues: fails when the issue cannot be created" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  CREATE_FAILS=1 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 1 ]
  assert_output_has "::warning::Could not file an issue: agnix AS-001: docs/a.md."
  [ ! -s "$TRACKED_FILE" ]
}

@test "agnix-file-issues: fails and files nothing when the open issues cannot be listed" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  LIST_FAILS=1 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 1 ]
  assert_output_has "Could not list the open issues; nothing filed or closed."
  refute_called "gh issue create"
}

@test "agnix-file-issues: files one issue per warning rule, typed Task and with no label, listing every file" {
  findings a.json "warning|AS-002|docs/a.md|1|first" "warning|AS-002|docs/b.md|2|second" "warning|AS-002|docs/a.md|1|first"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  grep -qF -- "--title agnix warnings: AS-002" "$STUB_DIR/created-args"
  refute_file_has "$STUB_DIR/created-args" "--label"
  grep -qF -- "api -X PATCH repos/owner/name/issues/11 -f type=Task" "$STUB_DIR/api-args"
  assert_file_has "$STUB_DIR/created-body" "reports warnings for \`AS-002\` in 2 files:"
  assert_file_has "$STUB_DIR/created-body" "- \`docs/a.md\`"
  assert_file_has "$STUB_DIR/created-body" "- \`docs/b.md\`"
  assert_file_has "$STUB_DIR/created-body" "<!-- agnix-warnings: AS-002 -->"
  [ "$(grep -c 'line 1: first' "$STUB_DIR/created-body")" -eq 1 ]
  [ "$(cat "$TRACKED_FILE")" = '- warnings `AS-002` in 2 files: #11' ]
}

@test "agnix-file-issues: a main run refreshes a warnings issue whose file list changed, and a pull request run does not" {
  findings a.json "warning|AS-002|docs/a.md|1|first"
  open_issues '5|agnix warnings: AS-002|stale body <!-- agnix-warnings: AS-002 -->'
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  refute_called "gh issue edit"
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_called "gh issue edit 5 --repo owner/name"
  assert_file_has "$STUB_DIR/edited-body" "- \`docs/a.md\`"
  assert_output_has "Checked #5: the stored body matches what was sent."
}

@test "agnix-file-issues: a main run closes issues for findings and warning rules agnix no longer reports" {
  findings a.json "error|AS-001|docs/a.md|3|still here"
  open_issues '5|x|<!-- agnix-finding: AS-001 docs/a.md -->' \
    '6|x|<!-- agnix-finding: OLD-001 docs/old.md -->' \
    '7|x|<!-- agnix-warnings: GONE-1 -->' \
    '8|unrelated issue|no marker'
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_called "gh issue close 6 --repo owner/name --comment agnix no longer reports \`OLD-001\` for \`docs/old.md\` on \`main\`"
  assert_called "gh issue close 7 --repo owner/name --comment agnix no longer reports \`GONE-1\` warnings on \`main\`"
  refute_called "gh issue close 5"
  refute_called "gh issue close 8"
}

@test "agnix-file-issues: a pull request run never closes anything" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  open_issues '6|x|<!-- agnix-finding: OLD-001 docs/old.md -->'
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  refute_called "gh issue close"
}

@test "agnix-file-issues: closes nothing when agnix checked no files" {
  printf '{"files_checked":0,"summary":{"errors":0},"diagnostics":[]}' > a.json
  open_issues '6|x|<!-- agnix-finding: OLD-001 docs/old.md -->'
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  refute_called "gh issue close"
}

@test "agnix-file-issues: with no findings, a pull request run files nothing and says so" {
  findings a.json
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_output_has "No agnix findings; no issues to file."
  [ ! -s "$CALLS_LOG" ]
}

@test "agnix-file-issues: unusable agnix output files and closes nothing, and warns" {
  echo 'not json' > a.json
  run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_output_has "::warning::No usable agnix output in a.json; nothing to file or close."
  [ ! -s "$CALLS_LOG" ]
}

@test "agnix-file-issues: exits 2 without the JSON file, without GITHUB_REPOSITORY, and with a bad MODE" {
  run bash "$SCRIPTS/agnix-file-issues.sh"
  [ "$status" -eq 2 ]
  assert_output_has "usage: GITHUB_REPOSITORY=owner/name MODE=pr|main agnix-file-issues.sh"
  findings a.json
  run env -u GITHUB_REPOSITORY bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 2 ]
  MODE=other run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 2 ]
  assert_output_has "MODE must be pr or main."
}

@test "agnix-file-issues: MODE=pr needs a numeric PR_NUMBER" {
  findings a.json
  run env MODE=pr bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 2 ]
  assert_output_has "MODE=pr needs a numeric PR_NUMBER."
  MODE=pr PR_NUMBER=abc run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 2 ]
}

@test "agnix-file-issues: keeps the issue when the account refuses the type" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  TYPE_FAILS=1 run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  assert_output_has "Could not set the type Bug on #11"
  assert_output_has "Checked #11: the stored body matches what was sent."
}

@test "agnix-file-issues: applies a label when one is asked for" {
  findings a.json "error|AS-001|docs/a.md|3|bad"
  ISSUE_LABEL=agent-docs run bash "$SCRIPTS/agnix-file-issues.sh" a.json
  [ "$status" -eq 0 ]
  grep -qF -- "--label agent-docs" "$STUB_DIR/created-args"
}
