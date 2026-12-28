#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PRIORITY_FIELD_ID=101 EFFORT_FIELD_ID=102 READINESS_FIELD_ID=103 POST_FAILS=""
  # ISSUE_STATUS: the issue's native Status, as JSON. STATUSES: the repository's statuses. READ_FAILS, SET_FAILS: gh refuses that call.
  export ISSUE_STATUS='{"name":"Backlog","category":{"key":"backlog"}}' READ_FAILS="" SET_FAILS=""
  export STATUSES='[{"id":"IS_B","name":"Backlog","category":{"key":"backlog"}},{"id":"IS_T","name":"Todo","category":{"key":"planned"}},{"id":"IS_N","name":"Next","category":{"key":"planned"}}]'
  stub gh '
case "$*" in
  "api graphql "*setIssueStatus*)
    [ -z "$SET_FAILS" ] || { echo "Resource not accessible by integration" >&2; exit 1; } ;;
  "api graphql "*planningStatuses*)
    [ -z "$READ_FAILS" ] || { echo "{\"errors\":[]}"; echo "Could not resolve to an Issue" >&2; exit 1; }
    [ -z "${ANSWER+set}" ] || { printf "%s" "$ANSWER"; exit 0; }
    printf "{\"data\":{\"repository\":{\"issue\":{\"id\":\"I_42\",\"status\":%s},\"planningStatuses\":{\"nodes\":%s}}}}\n" "$ISSUE_STATUS" "$STATUSES" ;;
  "api -X POST repos/owner/name/issues/"*"/issue-field-values --input -")
    cat >> "$STUB_DIR/payloads"
    echo >> "$STUB_DIR/payloads"
    [ -z "$POST_FAILS" ] || { echo "HTTP 403: Resource not accessible by integration" >&2; exit 1; } ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

@test "set-issue-fields: sets each named field on the issue, one call per field" {
  run bash "$SCRIPTS/set-issue-fields.sh" 42 Priority=High Effort=Medium Readiness=Ready
  [ "$status" -eq 0 ]
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":101,"value":"High"}]}'
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":102,"value":"Medium"}]}'
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":103,"value":"Ready"}]}'
  [ "$(grep -c 'api -X POST repos/owner/name/issues/42/issue-field-values' "$CALLS_LOG")" -eq 3 ]
}

@test "set-issue-fields: a refused write is a warning, and the script still exits 0" {
  POST_FAILS=1 run bash "$SCRIPTS/set-issue-fields.sh" 42 Priority=Urgent
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not set Priority to Urgent on #42"
}

@test "set-issue-fields: a field with no id configured is skipped with a warning" {
  unset EFFORT_FIELD_ID
  run bash "$SCRIPTS/set-issue-fields.sh" 42 Priority=High Effort=Medium
  [ "$status" -eq 0 ]
  assert_output_has "::warning::EFFORT_FIELD_ID is not set; Effort left unset on #42"
  [ "$(grep -c 'issue-field-values' "$CALLS_LOG")" -eq 1 ]
}

@test "set-issue-fields: Status=planned moves the issue to the first planned status, after its fields" {
  run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=planned Priority=Urgent
  [ "$status" -eq 0 ]
  assert_called "-f owner=owner -f name=name -F number=42"
  assert_called "-f issue=I_42 -f status=IS_T"
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":101,"value":"Urgent"}]}'
  [ "$(grep -n 'issue-field-values' "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n 'planningStatuses' "$CALLS_LOG" | cut -d: -f1)" ]
  [[ "$output" != *"::warning::"* ]]
}

@test "set-issue-fields: an issue with no Status is moved to the first planned status" {
  ISSUE_STATUS=null run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=planned
  [ "$status" -eq 0 ]
  assert_called "-f issue=I_42 -f status=IS_T"
}

@test "set-issue-fields: an issue already past the backlog keeps its Status" {
  ISSUE_STATUS='{"name":"In progress","category":{"key":"started"}}' run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=planned
  [ "$status" -eq 0 ]
  refute_called "setIssueStatus"
  [[ "$output" != *"::warning::"* ]]
}

@test "set-issue-fields: a refused Status write is a warning, and the fields are still set" {
  SET_FAILS=1 run bash "$SCRIPTS/set-issue-fields.sh" 42 Priority=Urgent Status=planned
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not set the Status of #42 to Todo: Resource not accessible by integration"
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":101,"value":"Urgent"}]}'
}

@test "set-issue-fields: a Status that cannot be read is a warning, and nothing is written to it" {
  READ_FAILS=1 run bash "$SCRIPTS/set-issue-fields.sh" 42 Priority=Urgent Status=planned
  [ "$status" -eq 0 ]
  assert_output_has "::warning::Could not read the Status of #42: Could not resolve to an Issue"
  refute_called "setIssueStatus"
  assert_file_has "$STUBS/payloads" '{"issue_field_values":[{"field_id":101,"value":"Urgent"}]}'
}

@test "set-issue-fields: an answer that is not the expected JSON is a warning, and the script still exits 0" {
  for answer in '{"data":{"repository":{"issue":null}}}' 'not json' ''; do
    ANSWER="$answer" run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=planned
    [ "$status" -eq 0 ]
    assert_output_has "::warning::Could not read the Status of #42: the answer names no issue."
  done
  refute_called "setIssueStatus"
}

@test "set-issue-fields: a repository with no planned status, or with statuses turned off, is a warning" {
  for list in '[{"id":"IS_B","name":"Backlog","category":{"key":"backlog"}}]' '[]' null; do
    STATUSES="$list" run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=planned
    [ "$status" -eq 0 ]
    assert_output_has "::warning::The repository has no status in the planned category; the Status of #42 is unchanged."
  done
  refute_called "setIssueStatus"
}

@test "set-issue-fields: a Status other than planned is a usage error, and nothing is written" {
  run bash "$SCRIPTS/set-issue-fields.sh" 42 Status=Todo
  [ "$status" -eq 2 ]
  assert_output_has "usage: set-issue-fields.sh"
  refute_called "gh api"
}

@test "set-issue-fields: an unknown field name is a usage error" {
  run bash "$SCRIPTS/set-issue-fields.sh" 42 Colour=Blue
  [ "$status" -eq 2 ]
  assert_output_has "unknown field: Colour"
  refute_called "issue-field-values"
}

@test "set-issue-fields: no issue number is a usage error" {
  run bash "$SCRIPTS/set-issue-fields.sh" abc Priority=High
  [ "$status" -eq 2 ]
  assert_output_has "usage: set-issue-fields.sh"
}
