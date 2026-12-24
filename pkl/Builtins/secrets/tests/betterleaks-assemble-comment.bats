#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export BETTERLEAKS_VERSION=1.2.3 RANGE="aaaaaaaaaaaa..bbbbbbbbbbbb" RUN_URL="https://example.test/run/1"
}

report() { printf '%s' "$1" > betterleaks.json; }

@test "betterleaks-assemble-comment: writes a PASS comment when the scan is clean" {
  report '[]'
  OUTCOME=clean run bash "$SCRIPTS/betterleaks-assemble-comment.sh" betterleaks.json
  [ "$status" -eq 0 ]
  assert_file_has comment.md "## Secret scan"
  assert_file_has comment.md "**PASS**: betterleaks 1.2.3 found no secrets in aaaaaaaaaaaa..bbbbbbbbbbbb."
  refute_file_has comment.md "| Rule |"
  assert_file_has comment.md "([run](https://example.test/run/1))"
}

@test "betterleaks-assemble-comment: writes a FAIL comment with a table of the findings, escaped, and never the secret" {
  report '[{"RuleID":"github-pat","File":"src/a|b.rs","StartLine":4,"Commit":"0123456789abcdef","Secret":"ghp_REALSECRET","Match":"token = ghp_REALSECRET"},
           {"RuleID":"generic-api-key","File":"@x/<y>.env","StartLine":1,"Commit":"fedcba9876543210","Secret":"s3cr3t"}]'
  OUTCOME=leaks run bash "$SCRIPTS/betterleaks-assemble-comment.sh" betterleaks.json
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**FAIL**: betterleaks 1.2.3 found 2 secret(s) in aaaaaaaaaaaa..bbbbbbbbbbbb."
  assert_file_has comment.md "| Rule | File | Line | Commit |"
  assert_file_has comment.md "| github-pat | src/a&#124;b.rs | 4 | 0123456789ab |"
  assert_file_has comment.md "| generic-api-key | &#64;x/&lt;y&gt;.env | 1 | fedcba987654 |"
  assert_file_has comment.md ".scaffold/betterleaks.toml"
  refute_file_has comment.md "REALSECRET"
  refute_file_has comment.md "s3cr3t"
}

@test "betterleaks-assemble-comment: lists at most 50 findings and counts the rest" {
  report "$(jq -n '[range(60) | {RuleID: "r", File: "f\(.)", StartLine: 1, Commit: "c"}]')"
  OUTCOME=leaks run bash "$SCRIPTS/betterleaks-assemble-comment.sh" betterleaks.json
  [ "$status" -eq 0 ]
  [ "$(grep -c '^| r |' comment.md)" -eq 50 ]
  assert_file_has comment.md "and 10 more."
}

@test "betterleaks-assemble-comment: says the scan did not finish on an error, even with no report" {
  OUTCOME=error run bash "$SCRIPTS/betterleaks-assemble-comment.sh" betterleaks.json
  [ "$status" -eq 0 ]
  assert_file_has comment.md "## Secret scan"
  assert_file_has comment.md "**ERROR**: betterleaks did not finish"
}

@test "betterleaks-assemble-comment: a leaks outcome with an unreadable report still fails the comment, without a table" {
  report 'not json'
  OUTCOME=leaks run bash "$SCRIPTS/betterleaks-assemble-comment.sh" betterleaks.json
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**FAIL**"
  refute_file_has comment.md "| Rule |"
}
