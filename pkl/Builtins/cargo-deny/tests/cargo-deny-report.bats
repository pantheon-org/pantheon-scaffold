#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export GITHUB_REPOSITORY=org/repo RUN_URL=https://example.test/run
  stub cargo-deny 'echo "cargo-deny 0.20.2"'
}

@test "cargo-deny report: a clean advisory check touches no issue" {
  stub cargo ':'
  stub gh ':'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo deny --locked check advisories"
  refute_called "gh issue"
}

@test "cargo-deny report: opens the tracking issue when none is open, and fails" {
  stub cargo 'echo "error[vulnerability]: RUSTSEC-0000-0000"; exit 1'
  stub gh 'case "$2" in list) echo "[]" ;; esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 1 ]
  assert_called "gh issue create --repo org/repo --title cargo-deny: new security advisories"
  refute_called "gh issue comment"
}

@test "cargo-deny report: comments on the open issue instead of opening a second" {
  stub cargo 'exit 1'
  stub gh 'case "$2" in list) echo "[{\"number\":7,\"title\":\"cargo-deny: new security advisories\"},{\"number\":3,\"title\":\"other\"}]" ;; esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 1 ]
  assert_called "gh issue comment 7 --repo org/repo"
  refute_called "gh issue create"
}

@test "cargo-deny report: the body holds the run URL and at most 50,000 bytes of output" {
  stub cargo 'head -c 200000 /dev/zero | tr "\0" a; exit 1'
  stub gh 'case "$2" in list) echo "[]" ;; create) cp "${@: -1}" "$BATS_TEST_TMPDIR/body" ;; esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 1 ]
  grep -q "https://example.test/run" "$BATS_TEST_TMPDIR/body"
  [ "$(wc -c < "$BATS_TEST_TMPDIR/body")" -lt 50300 ]
}
