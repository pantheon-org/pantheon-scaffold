#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  stub cargo ':'
}

@test "cargo-deny: runs the check with the extra arguments when the pinned version is installed" {
  stub cargo-deny 'echo "cargo-deny 0.20.2"'
  run bash "$SCRIPTS/cargo-deny.sh" --workspace advisories
  [ "$status" -eq 0 ]
  assert_called "cargo deny --locked check --workspace advisories"
  refute_called "cargo install"
}

@test "cargo-deny: installs the pinned version first when another version is installed" {
  stub cargo-deny 'echo "cargo-deny 0.19.0"'
  run bash "$SCRIPTS/cargo-deny.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo install cargo-deny --version 0.20.2 --locked"
  assert_called "cargo deny --locked check"
}

@test "cargo-deny: CARGO_DENY_VERSION overrides the pinned version" {
  stub cargo-deny 'echo "cargo-deny 0.20.2"'
  CARGO_DENY_VERSION=0.21.0 run bash "$SCRIPTS/cargo-deny.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo install cargo-deny --version 0.21.0 --locked"
}

@test "cargo-deny: fails when the check finds a problem" {
  stub cargo-deny 'echo "cargo-deny 0.20.2"'
  stub cargo 'case "$1" in deny) exit 1 ;; esac'
  run bash "$SCRIPTS/cargo-deny.sh"
  [ "$status" -eq 1 ]
}

@test "cargo-deny: fails when the install fails, and does not run the check" {
  stub cargo-deny 'echo "cargo-deny 0.1.0"'
  stub cargo 'case "$1" in install) exit 101 ;; esac'
  run bash "$SCRIPTS/cargo-deny.sh"
  [ "$status" -eq 101 ]
  refute_called "cargo deny"
}

@test "cargo-deny: passes the policy under .scaffold/ by path" {
  stub cargo-deny 'echo "cargo-deny 0.20.2"'
  cd "$WORK"
  mkdir -p .scaffold && : >.scaffold/deny.toml
  run bash "$SCRIPTS/cargo-deny.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo deny --locked --config .scaffold/deny.toml check"
}
