#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PRIORITY_FIELD_ID=101 EFFORT_FIELD_ID=102 READINESS_FIELD_ID=103 POST_FAILS=""
  stub gh '
case "$*" in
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
