#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
}

# report <critical> <high> <codeLosses JSON>: a Plumber results.json.
report() {
  jq -nc --argjson c "$1" --argjson h "$2" --argjson l "$3" \
    '{plumberScore:{counts:{critical:$c,high:$h,medium:0,low:0},codeLosses:$l}}' > results.json
}

assemble() { run bash "$SCRIPTS/plumber-assemble-comment.sh" results.json; }

@test "plumber-assemble-comment: says Critical findings block, and lists the controls worst first" {
  report 1 2 '[{"severity":"HIGH","code":"B-2","count":2},{"severity":"critical","code":"A-1","count":1}]'
  RUN_URL=https://example.com/run/1 assemble
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**1 Critical finding(s)** block this pull request."
  assert_file_has comment.md "| 1 | 2 | 0 | 0 |"
  [ "$(grep -E '^\| (Critical|High) \| `' comment.md)" = $'| Critical | `A-1` | 1 |\n| High | `B-2` | 2 |' ]
  assert_file_has comment.md "([run](https://example.com/run/1))"
}

@test "plumber-assemble-comment: says nothing blocks without a Critical finding, and draws no empty table" {
  report 0 0 '[]'
  assemble
  [ "$status" -eq 0 ]
  assert_file_has comment.md "No Critical findings, so nothing blocks this pull request."
  refute_file_has comment.md "<details>"
}

@test "plumber-assemble-comment: drops a control code that is not a plain identifier" {
  report 0 1 '[{"severity":"high","code":"x`|@team","count":1}]'
  assemble
  [ "$status" -eq 0 ]
  refute_file_has comment.md "@team"
}

@test "plumber-assemble-comment: caps the table and counts the rest" {
  report 0 27 "$(jq -nc '[range(27) | {severity:"high",code:"C-\(.)",count:1}]')"
  assemble
  [ "$status" -eq 0 ]
  [ "$(grep -c '^| High | `' comment.md)" -eq 25 ]
  assert_file_has comment.md "and 2 more controls."
}

@test "plumber-assemble-comment: a missing report replaces the old findings with a note" {
  echo "old findings" > comment.md
  assemble
  [ "$status" -eq 0 ]
  assert_file_has comment.md "Plumber produced no report for this run"
  refute_file_has comment.md "old findings"
}
