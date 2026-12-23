#!/usr/bin/env bats
# shellcheck disable=SC2016
# shellcheck disable=SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export GITHUB_STEP_SUMMARY
}

# A ruleset file in .github/rulesets/, the folder the workflow reads.
ruleset() { write_file ".github/rulesets/$1.json" "$2"; }

main_file() {
  cat <<'JSON'
{
  "name": "Protect main",
  "target": "branch",
  "enforcement": "active",
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    { "type": "required_status_checks", "parameters": { "required_status_checks": [
      { "context": "Cargo Deny" }, { "context": "Shell tests" }
    ] } }
  ]
}
JSON
}

tags_file() {
  cat <<'JSON'
{
  "name": "Protect all tags",
  "target": "tag",
  "enforcement": "active",
  "rules": [ { "type": "creation" }, { "type": "update" }, { "type": "deletion" } ]
}
JSON
}

# A live list and the live detail of each ruleset, answered by argument. MAIN_LIVE and TAGS_LIVE override the detail.
stub_live() {
  jq -n '[{id: 1, name: "Protect main"}, {id: 2, name: "Protect all tags"}]' > "$STUB_DIR/list.json"
  jq -n '{name: "Protect main", target: "branch", enforcement: "active", rules: [
    {type: "deletion"}, {type: "non_fast_forward"},
    {type: "required_status_checks", parameters: {required_status_checks: [{context: "Cargo Deny"}, {context: "Shell tests"}]}}
  ]}' > "$STUB_DIR/main.json"
  jq -n '{name: "Protect all tags", target: "tag", enforcement: "active", rules: [
    {type: "creation"}, {type: "update"}, {type: "deletion"}
  ]}' > "$STUB_DIR/tags.json"
  stub gh 'case "$*" in
    "api repos/owner/name/rulesets") cat "$STUB_DIR/list.json" ;;
    "api repos/owner/name/rulesets/1") cat "${MAIN_LIVE:-$STUB_DIR/main.json}" ;;
    "api repos/owner/name/rulesets/2") cat "${TAGS_LIVE:-$STUB_DIR/tags.json}" ;;
    *) echo "unexpected gh call: $*" >&2; exit 9 ;;
  esac'
}

@test "check-rulesets: every ruleset matches and the run stays green" {
  ruleset protect-main "$(main_file)"
  ruleset protect-all-tags "$(tags_file)"
  stub_live
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  refute_called "unexpected"
  [[ "$output" != *"::warning::"* ]]
  assert_output_has "2 ruleset file(s) checked: 2 match the live rulesets"
  assert_file_has "$GITHUB_STEP_SUMMARY" "All 2 rulesets match the live repository rulesets."
  assert_file_has "$GITHUB_STEP_SUMMARY" "| Protect main | matches | none |"
}

@test "check-rulesets: one warning per difference, in enforcement, rule types and required checks, and the run stays green" {
  ruleset protect-main "$(main_file)"
  stub_live
  jq -n '{name: "Protect main", target: "branch", enforcement: "evaluate", rules: [
    {type: "deletion"}, {type: "non_fast_forward"}, {type: "pull_request"},
    {type: "required_status_checks", parameters: {required_status_checks: [{context: "Cargo Deny"}]}}
  ]}' > "$STUB_DIR/different.json"
  MAIN_LIVE="$STUB_DIR/different.json" run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  assert_output_has '::warning::ruleset "Protect main": enforcement is "evaluate" in the live ruleset and "active" in protect-main.json'
  assert_output_has '::warning::ruleset "Protect main": rule types differ: the file has [deletion,non_fast_forward,required_status_checks], the live ruleset has [deletion,non_fast_forward,pull_request,required_status_checks]'
  assert_output_has '::warning::ruleset "Protect main": required checks differ: the file has [Cargo Deny,Shell tests], the live ruleset has [Cargo Deny]'
  assert_output_has "0 match the live rulesets, 1 differ"
  assert_file_has "$GITHUB_STEP_SUMMARY" "| Protect main | differs |"
}

@test "check-rulesets: a ruleset that is not applied is one warning, not a failure" {
  ruleset protect-main "$(main_file)"
  stub_live
  jq -n '[]' > "$STUB_DIR/empty.json"
  stub gh 'case "$*" in
    "api repos/owner/name/rulesets") cat "$STUB_DIR/empty.json" ;;
    *) echo "unexpected gh call: $*" >&2; exit 9 ;;
  esac'
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  assert_output_has '::warning::ruleset "Protect main" (protect-main.json) is not applied: the live repository has no ruleset with that name'
  assert_output_has "0 match the live rulesets, 0 differ, 1 are not applied"
  assert_file_has "$GITHUB_STEP_SUMMARY" "| Protect main | not applied |"
  assert_file_has "$GITHUB_STEP_SUMMARY" "0 of 1 rulesets match"
}

@test "check-rulesets: without the token it warns once, validates the files and skips the comparison" {
  ruleset protect-main "$(main_file)"
  GH_TOKEN= run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -c '::warning::cannot check the live rulesets' <<<"$output")" -eq 1 ]
  assert_output_has "the RULESET_READ_TOKEN secret is not set"
  assert_output_has "1 ruleset file(s) validated; the live comparison was skipped"
  refute_called "api "
  assert_file_has "$GITHUB_STEP_SUMMARY" "| Protect main | validated |"
  assert_file_has "$GITHUB_STEP_SUMMARY" "RULESET_READ_TOKEN"
}

@test "check-rulesets: a file that is not a ruleset is a warning, and the others are still checked" {
  ruleset broken 'not json'
  ruleset protect-all-tags "$(tags_file)"
  stub_live
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning::ruleset file broken.json is not a ruleset"
  assert_output_has "1 match the live rulesets, 0 differ, 0 are not applied, 1 are not a ruleset"
  assert_file_has "$GITHUB_STEP_SUMMARY" "| broken.json | invalid |"
  assert_file_has "$GITHUB_STEP_SUMMARY" "| Protect all tags | matches |"
}

@test "check-rulesets: a required check in a path-filtered workflow warns and names the option" {
  ruleset protect-main "$(main_file)"
  stub_live
  write_file ".github/workflows/cargo-deny.yml" "$(cat <<'YAML'
name: Cargo Deny
'on':
  pull_request:
    branches: [main]
    paths:
      - Cargo.toml
jobs:
  cargo-deny:
    name: Cargo Deny
    runs-on: ubuntu-latest
    steps: []
YAML
)"
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  assert_output_has '::warning::required check "Cargo Deny" in .github/rulesets/protect-main.json comes from .github/workflows/cargo-deny.yml, which is path-filtered on pull requests: set options.alwaysRun { "cargo-deny" } in the scaffold config and re-render, or remove the paths filter'
}

@test "check-rulesets: a required check in an unfiltered or job-gated workflow does not warn" {
  ruleset protect-main "$(main_file)"
  stub_live
  write_file ".github/workflows/cargo-deny.yml" "$(cat <<'YAML'
name: Cargo Deny
'on':
  pull_request:
    branches: [main]
jobs:
  changes:
    runs-on: ubuntu-latest
    steps: []
  cargo-deny:
    name: Cargo Deny
    needs: [changes]
    if: needs.changes.outputs.rust == 'true'
    runs-on: ubuntu-latest
    steps: []
YAML
)"
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  [[ "$output" != *"::warning::required check"* ]]
}

@test "check-rulesets: no ruleset folder warns once and stays green" {
  run bash "$SCRIPTS/check-rulesets.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning::no ruleset files under .github/rulesets"
  assert_file_has "$GITHUB_STEP_SUMMARY" "No ruleset files under"
}
