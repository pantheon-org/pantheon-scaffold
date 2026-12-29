#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  cd "$BATS_TEST_TMPDIR" || return 1
  export CHECK_LOG="$BATS_TEST_TMPDIR/check.log"
  : > "$CHECK_LOG"
}

comment() { cat "$BATS_TEST_TMPDIR/comment.md"; }

@test "scaffold-check comment: a failed install names mise lock and mise.lock" {
  INSTALL_OUTCOME=failure CHECK_OUTCOME=skipped run bash "$SCRIPTS/scaffold-check-comment.sh"
  [ "$status" -eq 0 ]
  [[ "$(comment)" == "<!-- scaffold-check-report -->"* ]]
  [[ "$(comment)" == *'**FAIL**'*'mise install --locked'* ]]
  [[ "$(comment)" == *'run `mise lock` and commit `mise.lock`'* ]]
}

@test "scaffold-check comment: drift names the files and the render command" {
  printf 'drift in 2 of 9 owned file(s):\n  .github/workflows/a.yml: different\n    line 1 on disk:  x: missing\n  b.sh: missing\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=failure run bash "$SCRIPTS/scaffold-check-comment.sh"
  [ "$status" -eq 0 ]
  [[ "$(comment)" == *'- `.github/workflows/a.yml` (different)'* ]]
  [[ "$(comment)" == *'- `b.sh` (missing)'* ]]
  [[ "$(comment)" != *'line 1 on disk'* ]]
  [[ "$(comment)" == *'run `pantheon-scaffold render` and commit the result'* ]]
}

@test "scaffold-check comment: a check that failed without drift shows its errors" {
  printf 'error: the lock is older than the config\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=failure run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" == *'error: the lock is older than the config'* ]]
  [[ "$(comment)" != *'`pantheon-scaffold render`'* ]]
}

@test "scaffold-check comment: a passing run says so" {
  INSTALL_OUTCOME=success CHECK_OUTCOME=success run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" == *'**PASS**'* ]]
}

@test "scaffold-check comment: a passing run with warnings lists them and tells the workflow to post" {
  printf 'preset presets/a.pkl\nwarning: .github/workflows/own.yml runs zizmor in job `scan`\nwarning: SECURITY.md line 1\ncheck ok: 9 owned file(s) match the render\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=success GITHUB_OUTPUT="$BATS_TEST_TMPDIR/output" run bash "$SCRIPTS/scaffold-check-comment.sh"
  [ "$status" -eq 0 ]
  [[ "$(comment)" == *'**PASS, with warnings**'* ]]
  [[ "$(comment)" == *"- \`.github/workflows/own.yml runs zizmor in job 'scan'\`"$'\n'"- \`SECURITY.md line 1\`"* ]]
  [[ "$(comment)" != *'check ok'* ]]
  [ "$(cat "$BATS_TEST_TMPDIR/output")" = "warnings=true" ]
}

@test "scaffold-check comment: without a warning on a passing check the workflow is not told to post" {
  : > "$BATS_TEST_TMPDIR/output"
  printf 'check ok: 9 owned file(s) match the render\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=success GITHUB_OUTPUT="$BATS_TEST_TMPDIR/output" run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" == *'**PASS**'* ]]
  [ ! -s "$BATS_TEST_TMPDIR/output" ]
  printf 'warning: a\nerror: b\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=failure GITHUB_OUTPUT="$BATS_TEST_TMPDIR/output" run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" == *'**FAIL**'* ]]
  [ ! -s "$BATS_TEST_TMPDIR/output" ]
}

@test "scaffold-check comment: a warning cannot mention anyone or leave its code span" {
  printf 'warning: @org/team `` </details> <!-- x --> ``` **bold**\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=success run bash "$SCRIPTS/scaffold-check-comment.sh"
  line="$(grep '^- ' "$BATS_TEST_TMPDIR/comment.md")"
  [[ "$line" != *@* && "$line" != *'<'* && "$line" != *'>'* ]]
  [ "$(tr -cd '`' <<< "$line")" = '``' ]
}

@test "scaffold-check comment: more than 50 warnings are counted, not listed" {
  for i in $(seq 1 53); do echo "warning: number $i"; done > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=success run bash "$SCRIPTS/scaffold-check-comment.sh"
  [ "$(grep -c '^- `' "$BATS_TEST_TMPDIR/comment.md")" -eq 50 ]
  [[ "$(comment)" == *'- and 3 more'* ]]
}

@test "scaffold-check comment: another failed step points to the log" {
  INSTALL_OUTCOME=skipped CHECK_OUTCOME=skipped RUN_URL=https://example.test/run run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" == *'**FAIL**'*'before the check ran'* ]]
  [[ "$(comment)" == *'https://example.test/run'* ]]
}

@test "scaffold-check comment: markup in a file name cannot mention anyone" {
  printf '  @org/`x`: different\n' > "$CHECK_LOG"
  INSTALL_OUTCOME=success CHECK_OUTCOME=failure run bash "$SCRIPTS/scaffold-check-comment.sh"
  [[ "$(comment)" != *'@org'* ]]
}
