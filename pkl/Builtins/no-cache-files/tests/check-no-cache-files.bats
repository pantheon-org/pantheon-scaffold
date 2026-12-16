#!/usr/bin/env bats
# shellcheck disable=SC2016

# The script is this repository's render, so its folder list is the Rust one: target, mutants.out and mutants.out.old, plus the
# folders every ecosystem shares (.cache, .pkl-gen/cache, .rumdl_cache).

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  git init -q -b main .
}

# file <path>: creates the file, and the folders above it.
file() {
  mkdir -p "$(dirname "$1")"
  echo x > "$1"
}

@test "check-no-cache-files: passes staged files outside every cache folder" {
  file src/main.rs
  file README.md
  run bash "$SCRIPTS/check-no-cache-files.sh" src/main.rs README.md
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "check-no-cache-files: fails a staged file under target and names the folder and the fix" {
  file target/debug/app
  run bash "$SCRIPTS/check-no-cache-files.sh" target/debug/app
  [ "$status" -eq 1 ]
  assert_output_has "  target"
  assert_output_has "git rm -r --cached <folder>"
  assert_output_has "without { \"no-cache-files\" }"
}

@test "check-no-cache-files: finds a cache folder at any depth and names it once" {
  file crates/a/target/one
  file crates/a/target/two
  run bash "$SCRIPTS/check-no-cache-files.sh" crates/a/target/one crates/a/target/two
  [ "$status" -eq 1 ]
  [ "$(printf '%s\n' "$output" | grep -c '^  crates/a/target$')" -eq 1 ]
}

@test "check-no-cache-files: a folder of two names matches only as a whole" {
  file .pkl-gen/cache/package/x.pkl
  file .pkl-gen/manifest.json
  file docs/cache/notes.md
  run bash "$SCRIPTS/check-no-cache-files.sh" .pkl-gen/cache/package/x.pkl .pkl-gen/manifest.json docs/cache/notes.md
  [ "$status" -eq 1 ]
  assert_output_has "  .pkl-gen/cache"
  [[ "$output" != *"docs/cache"* ]]
  [[ "$output" != *"manifest"* ]]
}

@test "check-no-cache-files: matches whole folder names, not a file or a longer name" {
  file target-notes.md
  file docs/target.md
  file my.cache/x
  file mutants.out.txt
  run bash "$SCRIPTS/check-no-cache-files.sh" target-notes.md docs/target.md my.cache/x mutants.out.txt
  [ "$status" -eq 0 ]
}

@test "check-no-cache-files: every Rust and shared folder is caught" {
  for dir in target mutants.out mutants.out.old .cache .rumdl_cache; do file "$dir/x"; done
  run bash "$SCRIPTS/check-no-cache-files.sh" target/x mutants.out/x mutants.out.old/x .cache/x .rumdl_cache/x
  [ "$status" -eq 1 ]
  for dir in target mutants.out mutants.out.old .cache .rumdl_cache; do assert_output_has "  $dir"; done
}

@test "check-no-cache-files: a deletion being committed is not checked" {
  run bash "$SCRIPTS/check-no-cache-files.sh" target/gone
  [ "$status" -eq 0 ]
}

@test "check-no-cache-files: --tracked reads every file git tracks" {
  file src/lib.rs
  file target/release/app
  git add src/lib.rs
  git add -f target/release/app
  run bash "$SCRIPTS/check-no-cache-files.sh" --tracked
  [ "$status" -eq 1 ]
  assert_output_has "  target"
}

@test "check-no-cache-files: --tracked passes a repository that tracks no cache folder" {
  file src/lib.rs
  file target/release/app
  git add src/lib.rs
  run bash "$SCRIPTS/check-no-cache-files.sh" --tracked
  [ "$status" -eq 0 ]
}

@test "check-no-cache-files: --root checks another repository" {
  mkdir other
  git -C other init -q -b main .
  mkdir -p other/.cache
  echo x > other/.cache/y
  git -C other add -f .cache/y
  run bash "$SCRIPTS/check-no-cache-files.sh" --root other --tracked
  [ "$status" -eq 1 ]
  assert_output_has "  .cache"
}

@test "check-no-cache-files: a path with a space is read whole" {
  file "my dir/target/x"
  git add -f "my dir/target/x"
  run bash "$SCRIPTS/check-no-cache-files.sh" --tracked
  [ "$status" -eq 1 ]
  assert_output_has "  my dir/target"
}
