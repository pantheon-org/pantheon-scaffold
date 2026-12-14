#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  write_file .github/issue-types/types.json "$(declared)"
}

declared() {
  cat <<'JSON'
{
  "types": [
    { "name": "Bug", "description": "An unexpected problem or behavior", "color": "RED", "isEnabled": true },
    { "name": "Spike", "description": "A question that needs evidence before a decision", "color": "PURPLE", "isEnabled": true },
    { "name": "Question", "description": "How something works, when it is not a bug or a change", "color": "PINK", "isEnabled": true }
  ],
  "fields": [
    { "name": "Priority", "dataType": "SINGLE_SELECT", "options": ["Urgent", "High", "Medium", "Low"] }
  ]
}
JSON
}

# stub_gh <live types> <live fields>: answers the three reads and records each create.
# The body is written to a file with a plain heredoc: a command substitution cannot hold the
# `*)` patterns of a case, because bash ends it at the first unbalanced parenthesis.
stub_gh() {
  printf '%s' "$1" > "$STUB_DIR/types.json"
  printf '%s' "$2" > "$STUB_DIR/fields.json"
  cat > "$STUB_DIR/gh-body" <<'SH'
case "$*" in
  *createIssueType*)
    name=""
    while [ $# -gt 0 ]; do
      case "$1" in
        -f) case "$2" in name=*) name="${2#name=}" ;; esac; shift 2 ;;
        *) shift ;;
      esac
    done
    printf '%s\n' "$name" >> "$STUB_DIR/created.txt"
    printf '{"data":{"createIssueType":{"issueType":{"id":"IT_new","name":"%s"}}}}' "$name"
    ;;
  *issueTypes*) cat "$STUB_DIR/types.json" ;;
  *issueFields*) cat "$STUB_DIR/fields.json" ;;
  *organization*) printf '{"data":{"organization":{"id":"O_1"}}}' ;;
  *user*) printf '{"data":{"user":{"id":"U_1"}}}' ;;
  *) printf 'unstubbed gh call: %s\n' "$*" >&2; exit 99 ;;
esac
SH
  stub gh 'exec /bin/bash "$STUB_DIR/gh-body" "$@"'
}

live_default() {
  cat <<'JSON'
{"data":{"organization":{"issueTypes":{"nodes":[
  {"name":"Task","description":"A specific piece of work","color":"YELLOW","isEnabled":true},
  {"name":"Bug","description":"An unexpected problem or behavior","color":"RED","isEnabled":true},
  {"name":"Feature","description":"A request, idea, or new functionality","color":"BLUE","isEnabled":true}
]}}}}
JSON
}

fields_default() {
  cat <<'JSON'
{"data":{"organization":{"issueFields":{"nodes":[{"name":"Priority"},{"name":"Effort"}]}}}}
JSON
}

@test "apply-issue-types: creates the declared types the account does not have" {
  stub_gh "$(live_default)" "$(fields_default)"
  run bash "$SCRIPTS/apply-issue-types.sh"
  [ "$status" -eq 0 ]
  assert_output_has "created issue type Spike"
  assert_output_has "created issue type Question"
  assert_output_has "2 created"
  [ "$(sort "$STUB_DIR/created.txt" | tr '\n' ' ')" = "Question Spike " ]
}

@test "apply-issue-types: leaves an existing type alone and warns when it differs" {
  stub_gh '{"data":{"organization":{"issueTypes":{"nodes":[{"name":"Spike","description":"A question that needs evidence before a decision","color":"RED","isEnabled":true},{"name":"Question","description":"How something works, when it is not a bug or a change","color":"PINK","isEnabled":true}]}}}}' "$(fields_default)"
  run bash "$SCRIPTS/apply-issue-types.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning::issue type Spike differs"
  assert_output_has "1 created"
  [ "$(cat "$STUB_DIR/created.txt")" = "Bug" ]
}

@test "apply-issue-types: --dry-run creates nothing" {
  stub_gh "$(live_default)" "$(fields_default)"
  run bash "$SCRIPTS/apply-issue-types.sh" --dry-run
  [ "$status" -eq 0 ]
  assert_output_has "would create issue type Spike"
  refute_called "createIssueType"
  [ ! -f "$STUB_DIR/created.txt" ]
}

@test "apply-issue-types: warns when a declared issue field is missing" {
  stub_gh "$(live_default)" '{"data":{"organization":{"issueFields":{"nodes":[{"name":"Effort"}]}}}}'
  run bash "$SCRIPTS/apply-issue-types.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning::issue field Priority is missing"
}

@test "apply-issue-types: --kind user reads the account of a person" {
  stub_gh "$(live_default)" "$(fields_default)"
  run bash "$SCRIPTS/apply-issue-types.sh" --owner thoroc --kind user
  [ "$status" -eq 0 ]
  assert_called "user(login"
}

@test "apply-issue-types: refuses a file that is not a types file" {
  write_file bad.json '{"nope": []}'
  run bash "$SCRIPTS/apply-issue-types.sh" --file bad.json
  [ "$status" -eq 2 ]
  assert_output_has "is not a types file"
}
