#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031

load test_helper

setup() {
  common_setup
  mkdir -p .github/rulesets
  cat > .github/rulesets/protect-main.json <<'JSON'
{
  "name": "Protect main",
  "target": "branch",
  "enforcement": "active",
  "rules": [
    { "type": "pull_request", "parameters": { "allowed_merge_methods": ["squash"] } },
    { "type": "required_status_checks", "parameters": { "required_status_checks": [ { "context": "Agent Policy" }, { "context": "zizmor" } ] } }
  ]
}
JSON
  cat > .github/rulesets/protect-all-tags.json <<'JSON'
{ "name": "Protect all tags", "target": "tag", "enforcement": "active", "rules": [ { "type": "creation" } ], "bypass_actors": [] }
JSON
  jq -n '[{id: 1, name: "Protect main"}, {id: 2, name: "Protect all tags"}]' > "$STUB_DIR/list.json"
  # main lacks one required check and carries a parameter the file does not model
  jq -n '{id: 1, name: "Protect main", target: "branch", enforcement: "active", bypass_actors: [], rules: [
    {type: "required_status_checks", parameters: {required_status_checks: [{context: "zizmor"}]}},
    {type: "pull_request", parameters: {allowed_merge_methods: ["squash"], require_extra: true}}
  ]}' > "$STUB_DIR/1.json"
  # tags matches the file, apart from the bypass the file cannot carry
  jq -n '{id: 2, name: "Protect all tags", target: "tag", enforcement: "active", rules: [{type: "creation"}],
    bypass_actors: [{actor_id: 42, actor_type: "Integration", bypass_mode: "always"}]}' > "$STUB_DIR/2.json"
  stub gh 'case "$*" in
    "api repos/owner/name/rulesets") cat "$STUB_DIR/list.json" ;;
    "api repos/owner/name/rulesets/1") cat "$STUB_DIR/1.json" ;;
    "api repos/owner/name/rulesets/2") cat "$STUB_DIR/2.json" ;;
    "api --method PUT repos/owner/name/rulesets/"*)
      [ -z "${PUT_FAILS:-}" ] || { echo "HTTP 403" >&2; exit 1; }
      cat "${@: -1}" > "$STUB_DIR/put-${4##*/}.json" ;;
    *) echo "unexpected gh call: $*" >&2; exit 9 ;;
  esac'
}

update() { run bash "$SCRIPTS/update-rulesets.sh" "$@"; }

@test "update-rulesets: the preview shows the difference and writes nothing" {
  update
  [ "$status" -eq 0 ]
  assert_output_has '"context": "Agent Policy"'
  assert_output_has '"Protect all tags": already matches'
  assert_output_has 'run again with --apply'
  refute_called 'PUT'
}

@test "update-rulesets: --apply updates only the ruleset that differs, keeping unmodelled parameters" {
  update --apply
  [ "$status" -eq 0 ]
  assert_called 'api --method PUT repos/owner/name/rulesets/1'
  refute_called 'PUT repos/owner/name/rulesets/2'
  jq -e '.rules[] | select(.type == "pull_request") | .parameters.require_extra' "$STUB_DIR/put-1.json"
  jq -e '[.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context] == ["Agent Policy", "zizmor"]' "$STUB_DIR/put-1.json"
}

@test "update-rulesets: a live bypass actor survives a file that names none" {
  jq '.rules = []' "$STUB_DIR/2.json" > "$STUB_DIR/2.new" && mv "$STUB_DIR/2.new" "$STUB_DIR/2.json"
  update --apply
  [ "$status" -eq 0 ]
  jq -e '.bypass_actors[0].actor_id == 42' "$STUB_DIR/put-2.json"
}

@test "update-rulesets: a file with no live ruleset fails and creates nothing" {
  jq -n '[{id: 1, name: "Protect main"}]' > "$STUB_DIR/list.json"
  update --apply
  [ "$status" -eq 1 ]
  assert_output_has '"Protect all tags": no live ruleset has this name'
  refute_called 'POST'
  assert_called 'PUT repos/owner/name/rulesets/1'
}

@test "update-rulesets: a refused update fails the run" {
  export PUT_FAILS=1
  update --apply
  [ "$status" -eq 1 ]
  assert_output_has 'HTTP 403'
}

@test "update-rulesets: an unknown argument is a usage error" {
  update --force
  [ "$status" -eq 2 ]
}
