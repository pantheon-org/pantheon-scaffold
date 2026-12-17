#!/usr/bin/env bash
# run-mutation-tests.sh
#
# The pre-push mutation step of hk.pkl: runs cargo-mutants on the branch diff against origin/main, only for the
# packages whose sources the diff touches (or both when .cargo/mutants.toml changed). The run is lowered to
# background QoS on macOS with taskpolicy and to nice 19 everywhere, and each cargo invocation is capped to half
# the logical CPUs. Only one worktree mutates at a time: a second push skips locally and leaves CI's Mutation tests
# job to gate the pull request. --in-diff keeps the mutants to lines the branch changed, so untouched files add none.
#
# Inputs: none beyond the git repository (origin/main must exist) and PATH.
#
# Usage: run-mutation-tests.sh
# Exit:  0 nothing to mutate, another live run holds the lock, or every mutant was caught;
#        1 cargo-mutants is missing or a cargo mutants command failed (survivor, build or test failure).

set -euo pipefail

say() { echo "mutation: $1"; }

changed="$(git diff --name-only origin/main...HEAD -- crates/scaffold-core/src crates/scaffold-cli/src crates/scaffold-release/src .cargo/mutants.toml)"
if [ -z "$changed" ]; then
  say "no mutated Rust source changed, skipping"
  exit 0
fi

if ! command -v cargo-mutants > /dev/null 2>&1; then
  echo "mutation: cargo-mutants 27.1.0 is not on the PATH; install it with cargo install cargo-mutants --version 27.1.0 --locked (the Mutation tests job of ci.yml runs it)" >&2
  exit 1
fi

lock_file="$(git rev-parse --git-common-dir)/pantheon-scaffold-mutation.lock"
acquire_lock() {
  if (
    set -C
    printf '%s\n' "$$" > "$lock_file"
  ) 2> /dev/null; then
    return 0
  fi
  local owner=""
  owner="$(cat "$lock_file" 2> /dev/null || true)"
  if [ -n "$owner" ] && kill -0 "$owner" 2> /dev/null; then
    return 1
  fi
  # A lock left by a killed hook: remove it and try once more; a racing hook fails the atomic create and skips.
  rm -f "$lock_file"
  (
    set -C
    printf '%s\n' "$$" > "$lock_file"
  ) 2> /dev/null
}

if ! acquire_lock; then
  say "another mutation run is active in this repository; skipping locally (the Mutation tests job of ci.yml still gates the pull request)"
  exit 0
fi

tmp="$(mktemp)"
cleanup() {
  rm -f "$tmp" "$lock_file"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

cpus="$(getconf _NPROCESSORS_ONLN 2> /dev/null || sysctl -n hw.ncpu 2> /dev/null || echo 4)"
tasks=$((cpus / 2))
if [ "$tasks" -lt 1 ]; then
  tasks=1
fi

git diff origin/main...HEAD > "$tmp"

# The git hook exports GIT_DIR and the rest; clear them so tests that create their own repositories do not touch this one.
run_mutants() {
  if command -v taskpolicy > /dev/null 2>&1; then
    env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_COMMON_DIR -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES -u GIT_QUARANTINE_PATH -u GIT_PREFIX -u GIT_CONFIG_PARAMETERS taskpolicy -b nice -n 19 cargo mutants "$@"
  else
    env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_COMMON_DIR -u GIT_OBJECT_DIRECTORY -u GIT_ALTERNATE_OBJECT_DIRECTORIES -u GIT_QUARANTINE_PATH -u GIT_PREFIX -u GIT_CONFIG_PARAMETERS nice -n 19 cargo mutants "$@"
  fi
}

if printf '%s\n' "$changed" | grep -Eq '^(crates/scaffold-core/src/|\.cargo/mutants\.toml$)'; then
  run_mutants --package scaffold-core --features schema --jobs 1 --jobserver-tasks "$tasks" --in-diff "$tmp"
fi
if printf '%s\n' "$changed" | grep -Eq '^(crates/scaffold-cli/src/|crates/scaffold-release/src/|\.cargo/mutants\.toml$)'; then
  run_mutants --package scaffold-cli --package scaffold-release --jobs 1 --jobserver-tasks "$tasks" --in-diff "$tmp"
fi
