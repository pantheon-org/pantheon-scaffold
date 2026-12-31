#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031



setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  FIELDS=$'Priority\t11\nEffort\t12\nStatus\t13'
  VARIABLES=""
  FAIL="none"
  export FIELDS VARIABLES FAIL
  stub gh 'case "$*" in
    *"$FAIL"*) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;
    "api orgs/{owner}/issue-fields "*) [ -z "$FIELDS" ] || printf "%s\n" "$FIELDS" ;;
    "api --paginate repos/{owner}/{repo}/actions/variables?per_page=30 "*) [ -z "$VARIABLES" ] || printf "%s\n" "$VARIABLES" ;;
    "api --silent -X POST repos/{owner}/{repo}/actions/variables "*) ;;
    "api --silent -X PATCH repos/{owner}/{repo}/actions/variables/"*) ;;
    *) echo "unexpected gh call: $*" >&2; exit 9 ;;
  esac'
}

variables() { run bash "$REPO_ROOT/pkl/Builtins/issue-field-variables/assets/issue-field-variables.sh" "$@"; }

refute_writes() {
  refute_called "-X POST"
  refute_called "-X PATCH"
}

@test "issue-field-variables: the preview shows what is missing or wrong and writes nothing" {
  VARIABLES=$'PRIORITY_FIELD_ID\t99'
  variables
  [ "$status" -eq 0 ]
  assert_output_has "PRIORITY_FIELD_ID: 99 -> 11"
  assert_output_has "EFFORT_FIELD_ID: not set -> 12"
  assert_output_has "run again with --apply"
  refute_writes
}

@test "issue-field-variables: --apply creates a missing variable and updates a wrong one" {
  VARIABLES=$'PRIORITY_FIELD_ID\t99'
  variables --apply
  [ "$status" -eq 0 ]
  assert_called "api --silent -X PATCH repos/{owner}/{repo}/actions/variables/PRIORITY_FIELD_ID -f name=PRIORITY_FIELD_ID -f value=11"
  assert_called "api --silent -X POST repos/{owner}/{repo}/actions/variables -f name=EFFORT_FIELD_ID -f value=12"
  [ "$(grep -c -- '-X ' "$CALLS_LOG")" -eq 2 ]
  assert_output_has "PRIORITY_FIELD_ID: set to 11"
}

@test "issue-field-variables: variables that are right are left alone" {
  VARIABLES=$'OTHER\t1\nEFFORT_FIELD_ID\t12\nPRIORITY_FIELD_ID\t11'
  variables --apply
  [ "$status" -eq 0 ]
  assert_output_has "PRIORITY_FIELD_ID: already 11"
  assert_output_has "EFFORT_FIELD_ID: already 12"
  refute_writes
  variables
  [ "$status" -eq 0 ]
  [[ "$output" != *"--apply"* ]]
}

@test "issue-field-variables: a field the organisation lacks fails and writes nothing" {
  FIELDS=$'Priority\t11\nEffort level\t12'
  variables --apply
  [ "$status" -eq 1 ]
  assert_output_has "the organisation has no issue field named Effort"
  refute_writes
}

@test "issue-field-variables: an id that is not a number fails and writes nothing" {
  FIELDS=$'Priority\t11\nEffort\tnull'
  variables --apply
  [ "$status" -eq 1 ]
  assert_output_has "no issue field named Effort"
  refute_writes
}

@test "issue-field-variables: fields that cannot be read fail, name the scope and write nothing" {
  FAIL="issue-fields"
  variables --apply
  [ "$status" -eq 1 ]
  assert_output_has "HTTP 404"
  assert_output_has "read:org"
  refute_writes
}

@test "issue-field-variables: variables that cannot be read fail and write nothing" {
  FAIL="--paginate"
  variables --apply
  [ "$status" -eq 1 ]
  assert_output_has "could not read the repository's variables"
  refute_writes
}

@test "issue-field-variables: a write that is refused fails, after trying the other one" {
  FAIL="PATCH"
  VARIABLES=$'PRIORITY_FIELD_ID\t99'
  variables --apply
  [ "$status" -eq 1 ]
  assert_output_has "could not set PRIORITY_FIELD_ID"
  assert_output_has "EFFORT_FIELD_ID: set to 12"
}

@test "issue-field-variables: any other argument is a usage error" {
  for args in "--write" "--apply --apply" "apply"; do
    # shellcheck disable=SC2086 # split on purpose
    variables $args
    [ "$status" -eq 2 ]
    assert_output_has "usage:"
  done
  [ ! -s "$CALLS_LOG" ]
}
