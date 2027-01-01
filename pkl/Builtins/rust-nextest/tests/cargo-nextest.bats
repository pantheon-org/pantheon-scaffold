#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo
  stub cargo 'echo "cargo $*"
case $1 in
  nextest) exit "${NEXTEST_STATUS:-0}" ;;
  test) [[ -z "${DOC_ERROR:-}" ]] || echo "$DOC_ERROR" >&2; exit "${DOC_STATUS:-0}" ;;
esac'
}

script() { run bash "$SCRIPTS/cargo-nextest.sh" --workspace --locked; }

@test "cargo-nextest: runs nextest and then the doctests with the same flags" {
  script
  [ "$status" -eq 0 ]
  assert_output_has "cargo nextest run --config-file .github/nextest.toml --no-tests=pass --workspace --locked"
  assert_output_has "cargo test --doc --workspace --locked"
}

@test "cargo-nextest: CARGO_RUNNER takes the cargo subcommands" {
  CARGO_RUNNER='echo runner' script
  [ "$status" -eq 0 ]
  assert_output_has "runner nextest run"
  assert_output_has "runner test --doc"
}

@test "cargo-nextest: a failing test stops before the doctests" {
  NEXTEST_STATUS=100 script
  [ "$status" -eq 100 ]
  [[ "$output" != *"test --doc"* ]]
  [[ "$output" != *"harness"* ]]
}

@test "cargo-nextest: says why when a test binary cannot be listed" {
  NEXTEST_STATUS=104 script
  [ "$status" -eq 104 ]
  assert_output_has 'harness = false'
  assert_output_has 'rustNextest = false'
}

@test "cargo-nextest: a failing doctest fails" {
  DOC_STATUS=101 script
  [ "$status" -eq 101 ]
}

@test "cargo-nextest: a workspace with no library passes" {
  DOC_STATUS=101 DOC_ERROR='error: no library targets found in package `b`' script
  [ "$status" -eq 0 ]
}

@test "cargo-nextest: refuses a config nextest would no longer read" {
  write_file .config/nextest.toml '[profile.default]'
  script
  [ "$status" -eq 1 ]
  assert_output_has "Move its settings into .github/nextest.toml"
}
