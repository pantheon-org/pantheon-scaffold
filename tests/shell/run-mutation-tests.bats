#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  new_repo
  git update-ref refs/remotes/origin/main HEAD
  # An 8-thread host: the hook caps cargo at 4 build/test jobs.
  stub getconf 'echo 8'
  # cargo-mutants is found with `command -v cargo-mutants`; the hook invokes it as `cargo mutants`.
  stub cargo-mutants ':'
  stub cargo 'exit "${CARGO_EXIT:-0}"'
  stub nice 'if [ "$1" = "-n" ]; then shift 2; fi; exec "$@"'
  stub taskpolicy 'if [ "$1" = "-b" ]; then shift; fi; exec "$@"'
}

@test "run-mutation-tests: mutates only scaffold-core when core source changed, under nice, taskpolicy and bounded jobs" {
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "taskpolicy -b nice -n 19 cargo mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks 4 --in-diff"
  assert_called "cargo mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks 4 --in-diff"
  refute_called "cargo mutants --package scaffold-cli"
  [ ! -e .git/pantheon-scaffold-mutation.lock ]
}

@test "run-mutation-tests: mutates only scaffold-cli and scaffold-release when only their source changed" {
  write_file crates/scaffold-cli/src/main.rs 'fn main() {}'
  commit_all "cli"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo mutants --package scaffold-cli --package scaffold-release --jobs 1 --jobserver-tasks 4 --in-diff"
  refute_called "cargo mutants --package scaffold-core"
}

@test "run-mutation-tests: runs both package commands when .cargo/mutants.toml changed" {
  write_file .cargo/mutants.toml 'exclude = []'
  commit_all "mutants config"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks 4 --in-diff"
  assert_called "cargo mutants --package scaffold-cli --package scaffold-release --jobs 1 --jobserver-tasks 4 --in-diff"
}

@test "run-mutation-tests: skips when no mutated Rust source changed" {
  write_file docs/readme.md '# docs'
  commit_all "docs"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_output_has "mutation: no mutated Rust source changed, skipping"
  refute_called "cargo mutants"
}

@test "run-mutation-tests: fails with the install command when cargo-mutants is missing" {
  rm "$STUBS/cargo-mutants"
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  run env PATH="$STUBS:/usr/bin:/bin" bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 1 ]
  assert_output_has "cargo-mutants 27.1.0 is not on the PATH"
  assert_output_has "cargo install cargo-mutants --version 27.1.0 --locked"
  refute_called "cargo mutants"
}

@test "run-mutation-tests: skips locally while another live hook holds the lock" {
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  echo "$$" > .git/pantheon-scaffold-mutation.lock
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_output_has "mutation: another mutation run is active"
  refute_called "cargo mutants"
  [ -f .git/pantheon-scaffold-mutation.lock ]
}

@test "run-mutation-tests: shares the lock across linked worktrees" {
  repo="$PWD"
  git worktree add -q "$WORK/wt" -b other
  cd "$WORK/wt" || return 1
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  echo "$$" > "$repo/.git/pantheon-scaffold-mutation.lock"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_output_has "mutation: another mutation run is active"
  refute_called "cargo mutants"
  [ -f "$repo/.git/pantheon-scaffold-mutation.lock" ]
}

@test "run-mutation-tests: clears a stale lock left by a dead hook" {
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  dead="$(bash -c 'echo $$')"
  echo "$dead" > .git/pantheon-scaffold-mutation.lock
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo mutants --package scaffold-core"
  [ ! -e .git/pantheon-scaffold-mutation.lock ]
}

@test "run-mutation-tests: falls back to nice when taskpolicy is unavailable" {
  rm "$STUBS/taskpolicy"
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  run env PATH="$STUBS:/usr/bin:/bin" bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "nice -n 19 cargo mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks 4 --in-diff"
  refute_called "taskpolicy"
}

@test "run-mutation-tests: leaves the lock and temp diff clean when cargo-mutants fails" {
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  CARGO_EXIT=1 run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 1 ]
  assert_called "cargo mutants --package scaffold-core"
  [ ! -e .git/pantheon-scaffold-mutation.lock ]
}

@test "run-mutation-tests: never asks cargo-mutants for zero jobserver tasks" {
  stub getconf 'echo 1'
  write_file crates/scaffold-core/src/lib.rs 'pub fn x() {}'
  commit_all "core"
  run bash "$SCRIPTS/run-mutation-tests.sh"
  [ "$status" -eq 0 ]
  assert_called "cargo mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks 1 --in-diff"
}
