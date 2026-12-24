#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# betterleaks itself is stubbed: the stub logs its arguments, writes a report and exits with $BL_EXIT, so these tests fix which commits the
# script asks betterleaks to scan and how its exit status becomes the `outcome` output.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo
  write_file a.txt one
  commit_all "first"
  FIRST="$(git rev-parse HEAD)"
  write_file b.txt two
  commit_all "second"
  SECOND="$(git rev-parse HEAD)"
  export FIRST SECOND
  stub betterleaks 'echo "{}" > betterleaks.json; exit "${BL_EXIT:-0}"'
}

@test "betterleaks-scan: scans the commits between BASE and HEAD and reports clean" {
  BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "betterleaks git . --no-banner --redact --exit-code 3 --report-format json --report-path betterleaks.json --log-opts=${FIRST}..${SECOND}"
  assert_file_has "$GITHUB_OUTPUT" "outcome=clean"
  assert_file_has "$GITHUB_OUTPUT" "range=${FIRST:0:12}..${SECOND:0:12}"
}

@test "betterleaks-scan: reports leaks when betterleaks exits with the leak code, and still exits 0" {
  BL_EXIT=3 BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_OUTPUT" "outcome=leaks"
}

@test "betterleaks-scan: reports an error when betterleaks fails for another reason" {
  BL_EXIT=1 BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_OUTPUT" "outcome=error"
}

@test "betterleaks-scan: falls back to every commit reachable from HEAD when BASE is all zeros" {
  BASE=0000000000000000000000000000000000000000 HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "--log-opts=${SECOND}"
  refute_called ".."
  assert_file_has "$GITHUB_OUTPUT" "range=every commit reachable from ${SECOND:0:12}"
}

@test "betterleaks-scan: falls back to every commit reachable from HEAD when BASE is not in the clone" {
  BASE=1234567890123456789012345678901234567890 HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "--log-opts=${SECOND}"
}

@test "betterleaks-scan: falls back when BASE is empty" {
  HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "--log-opts=${SECOND}"
}

@test "betterleaks-scan: MODE=full scans the whole history with no log options" {
  MODE=full BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  refute_called "--log-opts"
  assert_file_has "$GITHUB_OUTPUT" "range=the whole history"
}

@test "betterleaks-scan: passes the repository's .betterleaks.toml when there is one" {
  write_file .betterleaks.toml '[extend]'
  BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "--config .betterleaks.toml"
}

@test "betterleaks-scan: passes no config when the repository has none" {
  BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  refute_called "--config"
}

@test "betterleaks-scan: prefers .scaffold/betterleaks.toml over a root file" {
  write_file .betterleaks.toml '[extend]'
  write_file .scaffold/betterleaks.toml '[extend]'
  BASE="$FIRST" HEAD="$SECOND" run bash "$SCRIPTS/betterleaks-scan.sh"
  [ "$status" -eq 0 ]
  assert_called "--config .scaffold/betterleaks.toml"
  refute_called "--config .betterleaks.toml"
}
