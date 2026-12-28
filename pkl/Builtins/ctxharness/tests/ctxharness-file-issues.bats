#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export GITHUB_REPOSITORY=owner/name MODE=main STATE="$WORK/state"
  unset PR_NUMBER RUN_URL DRY_RUN
  mkdir -p "$STATE"
  # A gh that keeps what the script sends in $STUB_DIR:
  #   issues.json / issues-<n>.json  what the nth `issue list` returns (the last one, then `[]`, when there is no file for n)
  #   created-body, created-args     the body file and the arguments of the last `issue create`
  #   view-body                      what `issue view` returns instead of the stored body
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
    echo "$*" >> "$STUB_DIR/created-args"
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

# state <scan|run> <drift|pass|unchecked> [log text]: what ctxharness-report.sh leaves for one kind of finding.
state() {
  printf '%s\n' "$2" > "$STATE/$1.status"
  printf '%s\n' "${3:-}" > "$STATE/$1.log"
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

@test "ctxharness-file-issues: files one issue for scan drift, typed Bug and with no label, with a marker and the log, and no run link in it" {
  state scan drift $'AGENTS.md: `docs/gone.md` does not exist\n\x1b[31mred\x1b[0m'
  state run pass
  RUN_URL=https://example.test/run/1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  grep -qF -- "--title ctxharness scan: paths the agent docs name" "$STUB_DIR/created-args"
  refute_file_has "$STUB_DIR/created-args" "--label"
  grep -qF -- "api -X PATCH repos/owner/name/issues/11 -f type=Bug" "$STUB_DIR/api-args"
  [ "$(wc -l < "$STUB_DIR/created-args")" -eq 1 ]
  assert_file_has "$STUB_DIR/created-body" "<!-- ctxharness-drift: scan -->"
  assert_file_has "$STUB_DIR/created-body" 'AGENTS.md: `docs/gone.md` does not exist'
  refute_file_has "$STUB_DIR/created-body" $'\033'
  refute_file_has "$STUB_DIR/created-body" "example.test"
  assert_output_has "Checked #11: the stored body matches what was sent."
}

@test "ctxharness-file-issues: files one issue per kind of finding, not one per run" {
  state scan drift "scan says no"
  state run drift "run says no"
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  [ "$(wc -l < "$STUB_DIR/created-args")" -eq 2 ]
  grep -qF -- "ctxharness run: assertions in the config" "$STUB_DIR/created-args"
  assert_file_has "$STUB_DIR/created-body" "<!-- ctxharness-drift: run -->"
}

@test "ctxharness-file-issues: a pull request opens a missing issue" {
  state scan drift "scan says no"
  state run pass
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_called "gh issue create"
}

@test "ctxharness-file-issues: leaves an open issue alone, found by its marker, on a pull request even when the log changed" {
  state scan drift "a new problem"
  state run pass
  open_issues '5|something else|<!-- ctxharness-drift: scan -->'
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue create"
  refute_called "gh issue edit"
  refute_called "gh issue close"
}

@test "ctxharness-file-issues: finds an issue filed by hand by its title, the lowest number first" {
  state scan drift "x"
  state run pass
  open_issues '8|ctxharness scan: paths the agent docs name|' '6|ctxharness scan: paths the agent docs name|'
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue create"
}

@test "ctxharness-file-issues: a run on main refreshes an issue whose log changed, and only then" {
  state scan drift "the new log"
  state run pass
  open_issues '5|ctxharness scan: paths the agent docs name|old body <!-- ctxharness-drift: scan -->'
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_called "gh issue edit 5 --repo owner/name --body-file"
  assert_file_has "$STUB_DIR/edited-body" "the new log"

  # Run again with the body that was written: nothing to refresh.
  : > "$CALLS_LOG"
  jq -nc --rawfile b "$STUB_DIR/edited-body" '[{number:5,title:"ctxharness scan: paths the agent docs name",body:$b}]' > "$STUB_DIR/issues.json"
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue edit"
}

@test "ctxharness-file-issues: a run on main closes the issue once the drift is gone, and a pull request never does" {
  state scan pass
  state run pass
  open_issues '5|ctxharness scan: paths the agent docs name|<!-- ctxharness-drift: scan -->' '6|ctxharness run: assertions in the config|<!-- ctxharness-drift: run -->'
  MODE=pr PR_NUMBER=7 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue close"

  RUN_URL=https://example.test/run/1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_called "gh issue close 5 --repo owner/name --comment ctxharness no longer reports drift"
  assert_called "gh issue close 6 --repo owner/name"
}

@test "ctxharness-file-issues: closes nothing for a kind that was not checked" {
  state scan unchecked
  state run unchecked
  open_issues '5|ctxharness scan: paths the agent docs name|<!-- ctxharness-drift: scan -->'
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue close"
  refute_called "gh issue create"
}

@test "ctxharness-file-issues: closes the issue it just filed when an overlapping run filed a lower-numbered one" {
  state scan drift "x"
  state run pass
  open_issues '3|ctxharness scan: paths the agent docs name|<!-- ctxharness-drift: scan -->' > /dev/null
  mv "$STUB_DIR/issues.json" "$STUB_DIR/issues-2.json"
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_called "gh issue close 11 --repo owner/name --comment Duplicate of #3"
}

@test "ctxharness-file-issues: DRY_RUN reports what it would do and changes nothing" {
  state scan drift "x"
  state run pass
  DRY_RUN=1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_output_has "would create: ctxharness scan: paths the agent docs name"
  refute_called "gh issue create"
}

@test "ctxharness-file-issues: fails the step, not the build, when the stored body is not what was sent" {
  state scan drift "x"
  state run pass
  echo "something else" > "$STUB_DIR/view-body"
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 1 ]
  assert_output_has "::warning::The body stored on #11 does not match what was sent; check it by hand."
}

@test "ctxharness-file-issues: fails when the issue cannot be created" {
  state scan drift "x"
  state run pass
  CREATE_FAILS=1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 1 ]
  assert_output_has "::warning::Could not file an issue: ctxharness scan: paths the agent docs name."
}

@test "ctxharness-file-issues: files and closes nothing when the open issues cannot be listed" {
  state scan drift "x"
  state run pass
  LIST_FAILS=1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 1 ]
  assert_output_has "::warning::Could not list the open issues; nothing filed or closed."
  refute_called "gh issue create"
}

@test "ctxharness-file-issues: has nothing to do when the report left no state" {
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  refute_called "gh issue"
}

@test "ctxharness-file-issues: needs the state folder and the repository" {
  run bash "$SCRIPTS/ctxharness-file-issues.sh"
  [ "$status" -eq 2 ]
  unset GITHUB_REPOSITORY
  run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 2 ]
}

@test "ctxharness-file-issues: MODE must be pr or main" {
  MODE=other run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 2 ]
}

@test "ctxharness-file-issues: keeps the issue when the account refuses the type" {
  state scan drift "scan says no"
  state run pass
  TYPE_FAILS=1 run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  assert_output_has "Could not set the type Bug on #11"
}

@test "ctxharness-file-issues: applies a label when one is asked for" {
  state scan drift "scan says no"
  state run pass
  ISSUE_LABEL=agent-docs run bash "$SCRIPTS/ctxharness-file-issues.sh" "$STATE"
  [ "$status" -eq 0 ]
  grep -qF -- "--label agent-docs" "$STUB_DIR/created-args"
}
