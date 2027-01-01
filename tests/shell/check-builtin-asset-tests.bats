#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
}

check() { run bash "$SCRIPTS/check-builtin-asset-tests.sh" "$@"; }

@test "check-builtin-asset-tests: passes when each script is named by a test of its Builtin" {
  write_file pkl/Builtins/a/assets/one.sh
  write_file pkl/Builtins/a/tests/one.bats 'run bash "$BATS_TEST_DIRNAME/../assets/one.sh"'
  check
  [ "$status" -eq 0 ]
  assert_output_has "All 1 Builtin scripts are named by a bats test."
}

@test "check-builtin-asset-tests: a template may be named with or without .j2" {
  write_file pkl/Builtins/a/assets/one.sh.j2
  write_file pkl/Builtins/a/assets/two.sh.j2
  write_file pkl/Builtins/a/tests/a.bats $'sed x ../assets/one.sh.j2\nbash "$SCRIPTS/two.sh"'
  check
  [ "$status" -eq 0 ]
}

@test "check-builtin-asset-tests: fails and names a script with no test" {
  write_file pkl/Builtins/a/assets/one.sh
  write_file pkl/Builtins/a/tests/a.feature 'one.sh'
  check
  [ "$status" -eq 1 ]
  assert_output_has "pkl/Builtins/a/assets/one.sh: no .bats file in pkl/Builtins/a/tests/ names one.sh"
}

@test "check-builtin-asset-tests: a test in another Builtin does not count" {
  write_file pkl/Builtins/a/assets/one.sh
  write_file pkl/Builtins/b/tests/b.bats 'bash one.sh'
  check
  [ "$status" -eq 1 ]
}

@test "check-builtin-asset-tests: a comment or a longer name does not count" {
  write_file pkl/Builtins/a/assets/one.sh
  write_file pkl/Builtins/a/tests/a.bats $'# one.sh\n  # one.sh again\nbash not-one.sh one.shx'
  check
  [ "$status" -eq 1 ]
}

@test "check-builtin-asset-tests: fails when it finds no script to check" {
  mkdir -p pkl/Builtins/a/assets
  check
  [ "$status" -eq 2 ]
  assert_output_has "no .sh or .sh.j2 file under pkl/Builtins/*/assets/"
}

@test "check-builtin-asset-tests: every Builtin of this repository passes" {
  check "$REPO_ROOT/pkl/Builtins"
  [ "$status" -eq 0 ]
}
