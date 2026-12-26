#!/usr/bin/env bats
# shellcheck disable=SC2016

load test_helper

setup() {
  common_setup
  unset CLAUDECODE OPENCODE OPENCODE_SESSION_ID
  export HEAD_SHA=abc123abc123abc123
  jq -n '[{id: 1, name: "Protect main"}]' > "$STUB_DIR/rulesets.json"
  jq -n '{id: 1, name: "Protect main", target: "branch", enforcement: "active", source_type: "Repository", bypass_actors: [],
    conditions: {ref_name: {include: ["~DEFAULT_BRANCH"], exclude: []}},
    rules: [{type: "deletion"}, {type: "required_status_checks", parameters: {strict_required_status_checks_policy: true,
      required_status_checks: [{context: "Agent Policy"}, {context: "zizmor"}, {context: "Shell tests"}]}}]}' > "$STUB_DIR/ruleset.json"
  cp "$STUB_DIR/ruleset.json" "$STUB_DIR/original.json"
  pull
  jq -n '[{number: 5, auto_merge: null}]' > "$STUB_DIR/pulls.json"
  jq -n '{behind_by: 0}' > "$STUB_DIR/compare.json"
  jq -n '{statuses: [{context: "Shell tests", state: "success"}]}' > "$STUB_DIR/status.json"
  runs '[{id: 1, name: "zizmor", status: "completed", conclusion: "success"}]'
  stub sleep
  # The ruleset is kept in ruleset.json: a PUT replaces it, so a test reads what GitHub would hold afterwards.
  stub gh 'case "$*" in
    *"-X PUT"*"/merge "*)
      [ -z "${MERGE_SIGNALS:-}" ] || { kill -TERM "$PPID"; exit 1; }
      [ -z "${MERGE_FAILS:-}" ] || { echo "HTTP 405" >&2; exit 1; }
      cp "$STUB_DIR/ruleset.json" "$STUB_DIR/at-merge.json"
      jq ".merged = true" "$STUB_DIR/pull.json" > "$STUB_DIR/pull.new" && mv "$STUB_DIR/pull.new" "$STUB_DIR/pull.json" ;;
    *"-X PUT"*"/rulesets/1"*)
      n=$(($(cat "$STUB_DIR/puts" 2>/dev/null || echo 0) + 1)); echo "$n" > "$STUB_DIR/puts"
      [ "$n" -lt "${PUT_FAILS_FROM:-99}" ] || { echo "HTTP 403" >&2; exit 1; }
      cp "${@: -1}" "$STUB_DIR/ruleset.json" ;;
    *"/rulesets/1") cat "$STUB_DIR/ruleset.json" ;;
    *"/rulesets") cat "$STUB_DIR/rulesets.json" ;;
    *"/pulls/5") cat "$STUB_DIR/pull.json" ;;
    *"/pulls?"*) cat "$STUB_DIR/pulls.json" ;;
    *"/compare/"*) cat "$STUB_DIR/compare.json" ;;
    *"/status?"*) cat "$STUB_DIR/status.json" ;;
    *"/check-runs?"*) cat "$STUB_DIR/runs.json" ;;
    *) echo "unexpected gh call: $*" >&2; exit 9 ;;
  esac'
}

pull() {
  jq -n --arg sha "$HEAD_SHA" "{state: \"open\", draft: false, merged: false, title: \"ci: rename\", head: {sha: \$sha},
    base: {ref: \"main\", repo: {default_branch: \"main\"}}} ${1:-}" > "$STUB_DIR/pull.json"
}
runs() { jq -n "{check_runs: $1}" > "$STUB_DIR/runs.json"; }
merge() { run bash "$SCRIPTS/merge-without-agent-policy.sh" "$@"; }
restored() { diff <(jq -S .rules "$STUB_DIR/original.json") <(jq -S .rules "$STUB_DIR/ruleset.json"); }
untouched() {
  refute_called "-X PUT"
  restored
}

@test "merge-without-agent-policy: merges with only Agent Policy lifted, then puts it back" {
  merge 5 <<<y
  [ "$status" -eq 0 ]
  jq -e '[.rules[].parameters.required_status_checks[]?.context] == ["zizmor", "Shell tests"]' "$STUB_DIR/at-merge.json"
  assert_called "repos/{owner}/{repo}/pulls/5/merge -f merge_method=squash -f sha=$HEAD_SHA -f commit_title=ci: rename (#5)"
  restored
  assert_output_has "Merged #5"
  assert_output_has "Agent Policy is required again"
}

@test "merge-without-agent-policy: a refused merge puts the check back and fails" {
  MERGE_FAILS=1 merge 5 <<<y
  [ "$status" -eq 1 ]
  restored
  assert_output_has "#5 was not merged"
}

@test "merge-without-agent-policy: an interrupt puts the check back" {
  MERGE_SIGNALS=1 merge 5 <<<y
  [ "$status" -ne 0 ]
  restored
  assert_output_has "Agent Policy is required again"
}

@test "merge-without-agent-policy: a failed restore says so loudly and keeps a copy of the ruleset" {
  PUT_FAILS_FROM=2 merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "STILL NOT REQUIRED"
  assert_output_has "mise run rulesets:update -- --apply"
  copy=$(sed -n 's/^The ruleset as it was: //p' <<<"$output")
  diff <(jq -S .rules "$STUB_DIR/original.json") <(jq -S .rules "$copy")
}

@test "merge-without-agent-policy: changes nothing without a y" {
  merge 5 <<<""
  [ "$status" -eq 1 ]
  untouched
}

@test "merge-without-agent-policy: refuses inside an agent session" {
  CLAUDECODE=1 merge 5 <<<y
  [ "$status" -eq 1 ]
  untouched
}

@test "merge-without-agent-policy: wants a pull request number" {
  merge abc
  [ "$status" -eq 2 ]
  untouched
}

@test "merge-without-agent-policy: refuses a closed pull request, a draft and another base" {
  for change in '| .state = "closed"' '| .draft = true' '| .base.ref = "topic"'; do
    pull "$change"
    merge 5 <<<y
    [ "$status" -eq 1 ]
  done
  untouched
}

@test "merge-without-agent-policy: refuses a pull request behind its base" {
  jq -n '{behind_by: 2}' > "$STUB_DIR/compare.json"
  merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "behind main"
  untouched
}

@test "merge-without-agent-policy: refuses when another required check failed or never ran" {
  runs '[{id: 1, name: "zizmor", status: "completed", conclusion: "success"},
    {id: 2, name: "zizmor", status: "completed", conclusion: "failure"}]'
  jq -n '{statuses: []}' > "$STUB_DIR/status.json"
  merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "not green: zizmor"
  assert_output_has "not green: Shell tests"
  untouched
}

@test "merge-without-agent-policy: refuses when Agent Policy is already green" {
  jq '.statuses += [{context: "Agent Policy", state: "success"}]' "$STUB_DIR/status.json" > "$STUB_DIR/status.new"
  mv "$STUB_DIR/status.new" "$STUB_DIR/status.json"
  merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "merge it the normal way"
  untouched
}

@test "merge-without-agent-policy: refuses while another pull request has auto-merge on" {
  jq -n '[{number: 7, auto_merge: {merge_method: "squash"}}]' > "$STUB_DIR/pulls.json"
  merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "#7"
  untouched
}

@test "merge-without-agent-policy: refuses when the check is already missing from the ruleset" {
  jq 'del(.rules[1].parameters.required_status_checks[0])' "$STUB_DIR/ruleset.json" > "$STUB_DIR/r.new"
  mv "$STUB_DIR/r.new" "$STUB_DIR/ruleset.json"
  merge 5 <<<y
  [ "$status" -eq 1 ]
  assert_output_has "mise run rulesets:update -- --apply"
  refute_called "-X PUT"
}
