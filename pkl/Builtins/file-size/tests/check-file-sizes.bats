#!/usr/bin/env bats
# shellcheck disable=SC2016

# check-file-sizes.sh fails a change that grows a file past max(limit, the file's size at the base revision). Each test builds a
# repository with a `main` branch as the base and commits a change on a feature branch.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo "$WORK/repo"
  policy '10 **/*.rs'
  lines 30 big.rs
  lines 5 small.rs
  commit_all "base"
  git branch -M main
  git checkout -q -b feat/343-size
}

policy() {
  mkdir -p .github
  printf '%s\n' "$@" > .github/file-size-limits.conf
}

# lines <n> <path>: writes a file of exactly n lines.
lines() {
  mkdir -p "$(dirname "$2")"
  seq 1 "$1" > "$2"
}

check() { run bash "$SCRIPTS/check-file-sizes.sh" "${1:-main}"; }

@test "check-file-sizes: a new file at the limit passes" {
  lines 10 new.rs
  commit_all "add"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: a new file over the limit fails and names it with both numbers" {
  lines 11 new.rs
  commit_all "add"
  check
  [ "$status" -eq 1 ]
  assert_output_has "new.rs: 11 lines, over the limit of 10"
}

@test "check-file-sizes: a file grown past the limit fails" {
  lines 12 small.rs
  commit_all "grow"
  check
  [ "$status" -eq 1 ]
  assert_output_has "small.rs: 12 lines"
}

@test "check-file-sizes: a file already over the limit may shrink or stay the same size" {
  lines 20 big.rs
  commit_all "shrink"
  check
  [ "$status" -eq 0 ]
  seq 101 130 > big.rs
  commit_all "same size"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: a file already over the limit may not grow" {
  lines 31 big.rs
  commit_all "grow"
  check
  [ "$status" -eq 1 ]
  assert_output_has "big.rs: 31 lines, over the 30 it had at the base (limit 10)"
}

@test "check-file-sizes: an untouched file over the limit is not checked" {
  lines 6 small.rs
  commit_all "edit"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: a last line without a newline counts" {
  { seq 1 10; printf 'eleven'; } > new.rs
  commit_all "add"
  check
  [ "$status" -eq 1 ]
}

@test "check-file-sizes: a renamed file keeps the size it had under its old name" {
  git mv big.rs "moved big.rs"
  commit_all "rename"
  check
  [ "$status" -eq 0 ]
  echo extra >> "moved big.rs"
  commit_all "grow"
  check
  [ "$status" -eq 1 ]
  assert_output_has "moved big.rs: 31 lines, over the 30"
}

@test "check-file-sizes: the first matching limit line wins" {
  policy '50 legacy/**' '10 **/*.rs'
  lines 40 legacy/a.rs
  commit_all "add"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: an excluded path and a path no line matches are not checked" {
  policy '10 **/*.rs' 'exclude **/generated/**'
  lines 40 src/generated/a.rs
  lines 40 notes.md
  commit_all "add"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: a binary file is not counted" {
  policy '1 **'
  printf 'a\0\nb\0\nc\0\n' > blob.bin
  commit_all "add"
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: only committed work since the merge base is compared" {
  git checkout -q main
  lines 40 main-only.rs
  commit_all "main moves"
  git checkout -q feat/343-size
  lines 40 uncommitted.rs
  check
  [ "$status" -eq 0 ]
}

@test "check-file-sizes: a base that is not a commit cannot be checked" {
  check no-such-ref
  [ "$status" -eq 2 ]
  assert_output_has "no-such-ref"
}

@test "check-file-sizes: a missing policy cannot be checked" {
  rm .github/file-size-limits.conf
  check
  [ "$status" -eq 2 ]
  assert_output_has "file-size-limits.conf"
}

@test "check-file-sizes: a line that is not a limit or an exclude cannot be checked" {
  policy '10 **/*.rs' 'ten **/*.ts'
  check
  [ "$status" -eq 2 ]
  assert_output_has "ten **/*.ts"
}

@test "check-file-sizes: a policy with no limit cannot be checked" {
  policy '# nothing' 'exclude vendor/**'
  check
  [ "$status" -eq 2 ]
  assert_output_has "no limit"
}
