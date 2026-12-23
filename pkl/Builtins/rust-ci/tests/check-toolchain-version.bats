#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo
  write_file rust-toolchain.toml $'[toolchain]\nchannel = "1.96.1"'
  write_file .mise.toml 'rust = { version = "1.96.1" }'
  write_file mise.toml 'rust = { version = "1.0.0" }'
  write_file Cargo.toml $'[workspace.package]\nrust-version = "1.96"'
  for w in rust-ci cargo-deny; do
    write_file ".github/workflows/$w.yml" $'      - run: |\n          rustup toolchain install 1.96.1\n          rustup default 1.96.1'
  done
}

@test "check-toolchain-version: passes when every place names the toolchain of rust-toolchain.toml" {
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: toolchain 1.96.1 is used everywhere (rust-version 1.96)"
}

@test "check-toolchain-version: reads mise.toml when there is no .mise.toml" {
  rm .mise.toml
  write_file mise.toml 'rust = { version = "1.96.1" }'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 0 ]
}

@test "check-toolchain-version: runs from a subfolder of the repository" {
  mkdir -p crates/x && cd crates/x
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 0 ]
}

@test "check-toolchain-version: fails when the mise file disagrees" {
  write_file .mise.toml 'rust = { version = "1.95.0" }'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: .mise.toml has '1.95.0', rust-toolchain.toml has '1.96.1'"
}

@test "check-toolchain-version: fails when a workflow names another toolchain, and counts every mismatch" {
  write_file .github/workflows/rust-ci.yml $'          rustup toolchain install 1.90.0\n          rustup default 1.90.0'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: .github/workflows/rust-ci.yml has '1.90.0'"
  assert_output_has "error: 2 toolchain version mismatch(es)"
}

@test "check-toolchain-version: fails when a workflow names no toolchain" {
  write_file .github/workflows/cargo-deny.yml 'name: cargo-deny'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: .github/workflows/cargo-deny.yml names no toolchain version"
}

@test "check-toolchain-version: reads testing.yml when the testing recipe is merged and rust-ci.yml is gone" {
  mv .github/workflows/rust-ci.yml .github/workflows/testing.yml
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: toolchain 1.96.1 is used everywhere"
}

@test "check-toolchain-version: fails when testing.yml names another toolchain" {
  rm .github/workflows/rust-ci.yml
  write_file .github/workflows/testing.yml $'  build-test:\n    steps:\n      - run: |\n          rustup toolchain install 1.96.1\n  check:\n    steps:\n      - run: |\n          rustup default 1.90.0'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: .github/workflows/testing.yml has '1.90.0', rust-toolchain.toml has '1.96.1'"
  assert_output_has "error: 1 toolchain version mismatch(es)"
}

@test "check-toolchain-version: checks both rust-ci.yml and testing.yml when both exist" {
  write_file .github/workflows/testing.yml $'          rustup toolchain install 1.90.0'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: .github/workflows/testing.yml has '1.90.0'"
}

@test "check-toolchain-version: fails naming both files when neither rust-ci.yml nor testing.yml exists" {
  rm .github/workflows/rust-ci.yml
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: neither .github/workflows/rust-ci.yml nor .github/workflows/testing.yml exists"
}

@test "check-toolchain-version: fails when rust-version in Cargo.toml is not the major.minor" {
  write_file Cargo.toml 'rust-version = "1.95"'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mismatch: Cargo.toml rust-version has '1.95', rust-toolchain.toml has '1.96'"
}

@test "check-toolchain-version: fails when rust-toolchain.toml has no channel" {
  write_file rust-toolchain.toml '[toolchain]'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "no channel found in rust-toolchain.toml"
}

@test "check-toolchain-version: fails when there is no mise file" {
  rm .mise.toml mise.toml
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "no .mise.toml or mise.toml found"
}

@test "check-toolchain-version: fails once, before any comparison, on a two-part channel" {
  write_file rust-toolchain.toml $'[toolchain]\nchannel = "1.92"'
  write_file Cargo.toml $'[workspace.package]\nrust-version = "1.92"'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "error: rust-toolchain.toml channel '1.92' is not an X.Y.Z version"
  [[ "$output" != *mismatch:* ]]
}

@test "check-toolchain-version: fails once on a named channel" {
  write_file rust-toolchain.toml $'[toolchain]\nchannel = "stable"'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "error: rust-toolchain.toml channel 'stable' is not an X.Y.Z version"
  [[ "$output" != *mismatch:* ]]
}

@test "check-toolchain-version: fails once on an X.Y.Z channel with a suffix" {
  write_file rust-toolchain.toml $'[toolchain]\nchannel = "1.96.1-beta"'
  run bash "$SCRIPTS/check-toolchain-version.sh"
  [ "$status" -eq 1 ]
  assert_output_has "error: rust-toolchain.toml channel '1.96.1-beta' is not an X.Y.Z version"
  [[ "$output" != *mismatch:* ]]
}
