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

@test "cargo-deny report: files a Bug with the backlog sections and sets its fields" {
  export PRIORITY_FIELD_ID=1 EFFORT_FIELD_ID=2 READINESS_FIELD_ID=3
  stub cargo 'exit 1'
  stub gh 'case "$1 $2" in
    "issue list") echo "[]" ;;
    "issue create") cp "${@: -1}" "$BATS_TEST_TMPDIR/body"; echo "https://github.com/org/repo/issues/9" ;;
    "api graphql") case "$*" in *setIssueStatus*) [ -z "${STATUS_FAILS:-}" ] || { echo "status write refused" >&2; exit 1; } ;; *) printf "%s\n" "{\"data\":{\"repository\":{\"issue\":{\"id\":\"I_NEW\",\"status\":null},\"planningStatuses\":{\"nodes\":[{\"id\":\"IS_T\",\"name\":\"Todo\",\"category\":{\"key\":\"planned\"}}]}}}}" ;; esac ;;
    api\ *) cat >> "$BATS_TEST_TMPDIR/fields" ;;
  esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 1 ]
  assert_called "gh issue create --repo org/repo --title cargo-deny: new security advisories --type Bug"
  grep -q "^## Consumer impact" "$BATS_TEST_TMPDIR/body"
  grep -q "^## Acceptance criteria" "$BATS_TEST_TMPDIR/body"
  grep -q "^- \[ \] " "$BATS_TEST_TMPDIR/body"
  grep -q "^## Conditions of satisfaction" "$BATS_TEST_TMPDIR/body"
  assert_called "gh api -X POST repos/org/repo/issues/9/issue-field-values"
  grep -q '"value":"Urgent"' "$BATS_TEST_TMPDIR/fields"
  grep -q '"value":"Medium"' "$BATS_TEST_TMPDIR/fields"
  grep -q '"value":"Ready"' "$BATS_TEST_TMPDIR/fields"
  assert_called "-f issue=I_NEW -f status=IS_T"
}

@test "cargo-deny report: a refused Status leaves the issue filed and the exit status that of the check" {
  export PRIORITY_FIELD_ID=1 EFFORT_FIELD_ID=2 READINESS_FIELD_ID=3
  stub cargo 'exit 3'
  stub gh 'case "$1 $2" in
    "issue list") echo "[]" ;;
    "issue create") echo "https://github.com/org/repo/issues/9" ;;
    "api graphql") echo "status refused" >&2; exit 1 ;;
    api\ *) cat >> "$BATS_TEST_TMPDIR/fields" ;;
  esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 3 ]
  assert_output_has "Filed issue https://github.com/org/repo/issues/9."
  assert_output_has "::warning::Could not read the Status of #9: status refused"
  grep -q '"value":"Urgent"' "$BATS_TEST_TMPDIR/fields"
}

@test "cargo-deny report: files the issue without a type where the repository has none" {
  stub cargo 'exit 1'
  stub gh 'case "$1 $2" in
    "issue list") echo "[]" ;;
    "issue create") case "$*" in *--type*) exit 1 ;; esac; echo "https://github.com/org/repo/issues/9" ;;
  esac'
  run bash "$SCRIPTS/cargo-deny-report.sh"
  [ "$status" -eq 1 ]
  [[ "$output" == *"without an issue type"* ]]
  [[ "$output" == *"PRIORITY_FIELD_ID is not set"* ]]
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
  [ "$(wc -c < "$BATS_TEST_TMPDIR/body")" -lt 51000 ]
}
