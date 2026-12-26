#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  # This repository renders the agnix scripts into its local action (options.localActions), not into .github/scripts/.
  SCRIPTS="$REPO_ROOT/.github/actions/agnix"
  export AGNIX_VERSION=1.2.3
}

agnix_json() { printf '%s' "$1" > agnix.json; }

@test "agnix-assemble-comment: writes a PASS comment when the pull request introduces no errors" {
  agnix_json '{"summary":{"errors":2,"warnings":0},"files_checked":40,"diagnostics":[]}'
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -eq 0 ]
  assert_file_has comment.md "## agnix"
  assert_file_has comment.md "**PASS**: this pull request introduces no errors. agnix 1.2.3 checked 40 file(s): 2 error(s) already on \`main\`, 0 warning(s)."
  refute_file_has comment.md "| Rule | File |"
  refute_file_has comment.md "Warnings by rule"
}

@test "agnix-assemble-comment: writes a FAIL comment with a table of the introduced errors, escaped" {
  agnix_json '{"summary":{"errors":3,"warnings":0},"files_checked":10,"diagnostics":[]}'
  printf 'AS-001\tdocs/a|b.md\nCC-002\t@user/<x>.md\n' > introduced-errors.txt
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**FAIL**: this pull request introduces 2 error(s). agnix 1.2.3 checked 10 file(s): 1 other error(s) already on \`main\`, 0 warning(s)."
  assert_file_has comment.md "| Rule | File |"
  assert_file_has comment.md "| AS-001 | docs/a&#124;b.md |"
  assert_file_has comment.md "| CC-002 | &#64;user/&lt;x&gt;.md |"
}

@test "agnix-assemble-comment: lists at most 50 introduced errors" {
  agnix_json '{"summary":{"errors":60,"warnings":0},"files_checked":10,"diagnostics":[]}'
  for i in $(seq 1 60); do printf 'AS-001\tf%s.md\n' "$i"; done > introduced-errors.txt
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -c '^| AS-001 |' comment.md)" -eq 50 ]
}

@test "agnix-assemble-comment: includes the tracked issues and the warnings by rule when there are some" {
  agnix_json '{"summary":{"errors":0,"warnings":3},"files_checked":5,"diagnostics":[{"level":"warning","rule":"W-1"},{"level":"warning","rule":"W-1"},{"level":"warning","rule":"W-2"},{"level":"error","rule":"E-1"}]}'
  echo '- `E-1` in `a.md`: #4' > tracked-issues.md
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -eq 0 ]
  assert_file_has comment.md "Tracked in:"
  assert_file_has comment.md '- `E-1` in `a.md`: #4'
  assert_file_has comment.md "<details><summary>Warnings by rule</summary>"
  assert_file_has comment.md "- W-1: 2"
  assert_file_has comment.md "- W-2: 1"
}

@test "agnix-assemble-comment: fails and writes no comment when agnix.json is missing" {
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -ne 0 ]
  [ ! -e comment.md ]
}

@test "agnix-assemble-comment: fails when agnix.json is not JSON" {
  agnix_json 'not json'
  run bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -ne 0 ]
}

@test "agnix-assemble-comment: fails when AGNIX_VERSION is not set" {
  agnix_json '{"summary":{"errors":0,"warnings":0},"files_checked":1,"diagnostics":[]}'
  run env -u AGNIX_VERSION bash "$SCRIPTS/agnix-assemble-comment.sh"
  [ "$status" -ne 0 ]
}
