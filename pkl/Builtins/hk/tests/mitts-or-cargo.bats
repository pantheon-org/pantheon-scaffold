#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  stub cargo 'exit "${CARGO_EXIT:-0}"'
  stub mitts 'exit "${MITTS_EXIT:-0}"'
}

@test "mitts-or-cargo: builds with Mitts when mise finds it installed" {
  stub mise 'if [ "$1" = which ] && [ "$2" = mitts ]; then echo "$STUBS/mitts"; else exit 1; fi'
  run bash "$SCRIPTS/mitts-or-cargo.sh" test --workspace --exclude scaffold-features --locked
  [ "$status" -eq 0 ]
  assert_called "mitts test --workspace --exclude scaffold-features --locked"
  refute_called "cargo "
  assert_output_has "building with Mitts"
}

@test "mitts-or-cargo: puts the rustup toolchain first on the PATH Mitts sees" {
  mkdir -p "$STUB_DIR/toolchain/bin"
  printf '#!/bin/sh\n' > "$STUB_DIR/toolchain/bin/cargo"
  chmod +x "$STUB_DIR/toolchain/bin/cargo"
  stub mise 'if [ "$1" = which ] && [ "$2" = mitts ]; then echo "$STUBS/mitts"; else exit 1; fi'
  stub rustup 'if [ "$1" = which ] && [ "$2" = cargo ]; then echo "$STUB_DIR/toolchain/bin/cargo"; else exit 1; fi'
  stub mitts 'echo "${PATH%%:*}" > "$STUB_DIR/first-on-path"'
  run bash "$SCRIPTS/mitts-or-cargo.sh" test --workspace --locked
  [ "$status" -eq 0 ]
  [ "$(cat "$STUB_DIR/first-on-path")" = "$STUB_DIR/toolchain/bin" ]
}

@test "mitts-or-cargo: leaves the PATH alone for Mitts when rustup is not installed" {
  stub mise 'if [ "$1" = which ] && [ "$2" = mitts ]; then echo "$STUBS/mitts"; else exit 1; fi'
  stub rustup 'exit 1'
  stub mitts 'echo "${PATH%%:*}" > "$STUB_DIR/first-on-path"'
  run bash "$SCRIPTS/mitts-or-cargo.sh" test --workspace --locked
  [ "$status" -eq 0 ]
  [ "$(cat "$STUB_DIR/first-on-path")" = "$STUBS" ]
}

@test "mitts-or-cargo: falls back to cargo when mise cannot find Mitts" {
  stub mise 'exit 1'
  run bash "$SCRIPTS/mitts-or-cargo.sh" build --workspace --locked
  [ "$status" -eq 0 ]
  assert_called "cargo build --workspace --locked"
  refute_called "mitts build"
  assert_output_has "Mitts is not installed"
}

@test "mitts-or-cargo: falls back to cargo when mise prints a path that is not an executable" {
  stub mise 'echo "$STUB_DIR/nowhere/mitts"'
  run bash "$SCRIPTS/mitts-or-cargo.sh" check --workspace --all-targets --locked
  [ "$status" -eq 0 ]
  assert_called "cargo check --workspace --all-targets --locked"
  refute_called "mitts check"
}

@test "mitts-or-cargo: falls back to cargo when mise is not on the PATH" {
  run env PATH="$STUBS:/usr/bin:/bin" bash "$SCRIPTS/mitts-or-cargo.sh" build --workspace --locked
  [ "$status" -eq 0 ]
  assert_called "cargo build --workspace --locked"
  refute_called "mitts build"
}

@test "mitts-or-cargo: exits with the build command's status" {
  stub mise 'exit 1'
  CARGO_EXIT=3 run bash "$SCRIPTS/mitts-or-cargo.sh" test --workspace --locked
  [ "$status" -eq 3 ]
}

@test "mitts-or-cargo: fails with usage when given no subcommand" {
  run bash "$SCRIPTS/mitts-or-cargo.sh"
  [ "$status" -eq 2 ]
  assert_output_has "usage: mitts-or-cargo.sh"
  refute_called "cargo"
  refute_called "mitts"
}
