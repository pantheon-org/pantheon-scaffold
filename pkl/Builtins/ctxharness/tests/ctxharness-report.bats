#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export CTXHARNESS_VERSION=1.2.3 CTXHARNESS_BIN=ctxharness RUN_URL="https://example.test/run/1"
  printf 'version: 1\n' > .ctxharness.yml
  printf 'See `docs/a.md` and `*.bats`.\n' > AGENTS.md
}

# A stand-in for the installed ctxharness: `scan` prints the doc it was given and exits with $SCAN_EXIT; `run` prints a line and exits with $RUN_EXIT.
stub_ctxharness() {
  stub ctxharness 'case "$1" in
    scan) echo "Tip: .ctxharness.yml found"; echo "Scanning $2"; cat "$2"; exit "${SCAN_EXIT:-0}" ;;
    run) printf "\033[32m✓ All 1 assertion passed\033[0m\n"; exit "${RUN_EXIT:-0}" ;;
  esac'
}

@test "ctxharness-report: writes a PASS report with the pinned version when scan and run pass" {
  stub_ctxharness
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  assert_called "ctxharness scan .ctxharness-scan/AGENTS.md"
  assert_called "ctxharness run --config .ctxharness.yml --no-trend"
  refute_called "CLAUDE.md"
  assert_file_has comment.md "<!-- ctxharness-report -->"
  assert_file_has comment.md "## Agent docs"
  assert_file_has comment.md "**PASS**: ctxharness 1.2.3"
  assert_file_has comment.md "([run](https://example.test/run/1))"
  assert_file_has comment.md "Scanning AGENTS.md"
  assert_file_has comment.md "✓ All 1 assertion passed"
  refute_file_has comment.md "Tip:"
  refute_file_has comment.md $'\033'
  assert_file_has "$GITHUB_STEP_SUMMARY" "## Agent docs"
  [ ! -e .ctxharness-scan ]
}

@test "ctxharness-report: un-backticks the ignored names in the copy it scans, and leaves the doc alone" {
  printf '# globs\n*.bats   # an extension\n\n' > .ctxharness-ignore
  stub_ctxharness
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  assert_file_has comment.md 'See `docs/a.md` and *.bats.'
  assert_file_has AGENTS.md 'and `*.bats`.'
}

@test "ctxharness-report: reports DRIFT and warns, but still exits 0, when scan finds a missing path" {
  stub_ctxharness
  SCAN_EXIT=1 run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**DRIFT**"
  assert_output_has "::warning::ctxharness reported agent-doc drift"
}

@test "ctxharness-report: reports DRIFT when an assertion fails" {
  stub_ctxharness
  RUN_EXIT=1 run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  assert_file_has comment.md "**DRIFT**"
}

@test "ctxharness-report: scans without running assertions when there is no config" {
  rm .ctxharness.yml
  stub_ctxharness
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  refute_called " run "
  assert_file_has comment.md "**PASS**"
  refute_file_has comment.md "ctxharness run)"
}

@test "ctxharness-report: skips without calling ctxharness when there is nothing to check" {
  rm .ctxharness.yml AGENTS.md
  stub ctxharness 'exit 99'
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  refute_called "ctxharness "
  assert_file_has comment.md "**SKIPPED**"
  assert_output_has "::notice::"
}

@test "ctxharness-report: fails as a usage error without CTXHARNESS_VERSION" {
  unset CTXHARNESS_VERSION
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -ne 0 ]
  assert_output_has "CTXHARNESS_VERSION is required"
}

@test "ctxharness-report: leaves a status and a log for each kind in CTXHARNESS_STATE_DIR, for the issue-filing script" {
  stub_ctxharness
  SCAN_EXIT=1 CTXHARNESS_STATE_DIR=state run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  [ "$(cat state/scan.status)" = drift ]
  [ "$(cat state/run.status)" = pass ]
  grep -qF "Scanning AGENTS.md" state/scan.log
  grep -qF "All 1 assertion passed" state/run.log
}

@test "ctxharness-report: marks a kind that was not checked as unchecked, so the issue-filing script closes nothing" {
  rm .ctxharness.yml AGENTS.md
  stub_ctxharness
  CTXHARNESS_STATE_DIR=state run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  [ "$(cat state/scan.status)" = unchecked ]
  [ "$(cat state/run.status)" = unchecked ]
}

@test "ctxharness-report: writes no state without CTXHARNESS_STATE_DIR" {
  stub_ctxharness
  run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  [ ! -e state ]
}

@test "ctxharness-report: prefers the config under .github/" {
  mkdir -p .github
  mv .ctxharness.yml .github/ctxharness.yml
  stub_ctxharness
  run bash "$SCRIPTS/ctxharness-report.sh"
  [ "$status" -eq 0 ]
  assert_called "ctxharness run --config .github/ctxharness.yml --no-trend"
}

@test "ctxharness-report: downloads nothing, running the copy CTXHARNESS_BIN names" {
  stub_ctxharness
  mv "$(command -v ctxharness)" "$BATS_TEST_TMPDIR/installed-ctxharness"
  stub npx 'exit 99'
  CTXHARNESS_BIN="$BATS_TEST_TMPDIR/installed-ctxharness" run bash "$SCRIPTS/ctxharness-report.sh" comment.md
  [ "$status" -eq 0 ]
  refute_called "npx"
  assert_file_has comment.md "**PASS**"
}
