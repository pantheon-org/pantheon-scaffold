#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  new_repo
  write_file pkl/Pins.pkl 'pins { a { sha = "1111111111111111111111111111111111111111"; version = "v1.0.0" } }'
  write_file .scaffold/manifest.json '{"files":{}}'
  write_file .github/workflows/ci.yml 'name: ci'
  commit_all baseline
  # The freshness record and the output folder live outside the checkout, so git status does not see them.
  FRESH="$BATS_TEST_TMPDIR/freshness.json"
  OUT="$BATS_TEST_TMPDIR/out"
  echo '{"schemaVersion":1,"lastSuccessfulPinCheck":"2026-12-06T09:00:00Z"}' > "$FRESH"
}

@test "collect-pin-update: tars the modified pin files with their list, the freshness record and the summary" {
  echo '# changed' >> pkl/Pins.pkl
  echo '# changed' >> .github/workflows/ci.yml
  echo 'Pins moved.' > "$BATS_TEST_TMPDIR/summary.md"
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH" "$BATS_TEST_TMPDIR/summary.md"
  [ "$status" -eq 0 ]
  assert_output_has "collected 2 changed file(s) into $OUT/pin-update.tar"
  members="$(tar -tf "$OUT/pin-update.tar" | LC_ALL=C sort)"
  [[ "$members" == *"changed.txt"* ]]
  [[ "$members" == *"freshness.json"* ]]
  [[ "$members" == *"summary.md"* ]]
  [[ "$members" == *"tree/.github/workflows/ci.yml"* ]]
  [[ "$members" == *"tree/pkl/Pins.pkl"* ]]
  [ "$(tar -xOf "$OUT/pin-update.tar" changed.txt)" = $'.github/workflows/ci.yml\npkl/Pins.pkl' ]
}

@test "collect-pin-update: no change at all is a valid answer, and the tar holds the freshness record alone" {
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH"
  [ "$status" -eq 0 ]
  assert_output_has "collected 0 changed file(s)"
  [ -z "$(tar -xOf "$OUT/pin-update.tar" changed.txt)" ]
  [[ "$(tar -tf "$OUT/pin-update.tar")" == *"freshness.json"* ]]
}

@test "collect-pin-update: refuses a file outside the list of pin files, and writes nothing" {
  echo '# changed' >> pkl/Pins.pkl
  write_file crates/lib.rs
  git add crates/lib.rs
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH"
  [ "$status" -eq 1 ]
  assert_output_has "refused: A  crates/lib.rs (only modified files may change)"
  [ ! -e "$OUT/pin-update.tar" ]
}

@test "collect-pin-update: refuses an untracked file" {
  write_file .github/workflows/new.yml 'name: new'
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH"
  [ "$status" -eq 1 ]
  assert_output_has "only modified files may change"
}

@test "collect-pin-update: refuses a modified file that is not on the list" {
  write_file README.md 'x'
  commit_all readme
  echo '# changed' >> README.md
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH"
  [ "$status" -eq 1 ]
  assert_output_has "refused: README.md is outside the list of files a pin update may change"
}

@test "collect-pin-update: refuses a deleted file" {
  rm .github/workflows/ci.yml
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$FRESH"
  [ "$status" -eq 1 ]
  assert_output_has "only modified files may change"
}

@test "collect-pin-update: refuses when there is no freshness record" {
  run bash "$SCRIPTS/collect-pin-update.sh" "$OUT" "$BATS_TEST_TMPDIR/missing.json"
  [ "$status" -eq 1 ]
  assert_output_has "refused: there is no freshness record"
}

@test "collect-pin-update: fails with a usage message when it gets no arguments" {
  run bash "$SCRIPTS/collect-pin-update.sh"
  [ "$status" -ne 0 ]
  assert_output_has "usage: collect-pin-update.sh"
}
