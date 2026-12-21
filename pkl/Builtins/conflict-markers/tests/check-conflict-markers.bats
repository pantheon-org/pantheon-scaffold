#!/usr/bin/env bats
# shellcheck disable=SC2016

# No fixture writes a marker literally: this repository runs the check on its own tracked files, so every marker is built
# at run time with `marker`.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  git init -q -b main .
}

# marker <char>: seven of <char>, the length git writes.
marker() {
  printf '%s' "$1$1$1$1$1$1$1"
}

# conflicted <path>: writes a file with a whole conflict block in it, and the folders above it.
conflicted() {
  mkdir -p "$(dirname "$1")"
  printf 'before\n%s HEAD\nours\n%s\ntheirs\n%s topic\nafter\n' "$(marker '<')" "$(marker '=')" "$(marker '>')" > "$1"
}

@test "check-conflict-markers: passes a tracked tree with no marker" {
  echo "clean" > README.md
  git add README.md
  run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "check-conflict-markers: fails a tracked conflict block and names each line and the fix" {
  conflicted src/main.rs
  git add src/main.rs
  run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
  [ "$status" -eq 1 ]
  assert_output_has "  src/main.rs:2:"
  assert_output_has "  src/main.rs:4:"
  assert_output_has "  src/main.rs:6:"
  assert_output_has "Resolve the conflict"
}

@test "check-conflict-markers: each of the three markers fails on its own" {
  local c
  for c in '<' '=' '>'; do
    rm -rf ./* .git
    git init -q -b main .
    if [ "$c" = "=" ]; then printf 'a\n%s\nb\n' "$(marker "$c")" > f.txt; else printf 'a\n%s branch\nb\n' "$(marker "$c")" > f.txt; fi
    git add f.txt
    run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
    [ "$status" -eq 1 ]
    assert_output_has "  f.txt:2:"
  done
}

@test "check-conflict-markers: a marker in the middle of a line, or a longer run, is not a marker" {
  printf 'x %s HEAD\n%s=\n%s<< HEAD\n' "$(marker '<')" "$(marker '=')" "$(marker '<')" > notes.md
  git add notes.md
  run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
  [ "$status" -eq 0 ]
}

@test "check-conflict-markers: --tracked reads the whole repository from a subfolder" {
  conflicted docs/page.md
  mkdir -p src
  git add docs/page.md
  cd src
  run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
  [ "$status" -eq 1 ]
  assert_output_has "  docs/page.md:2:"
}

@test "check-conflict-markers: staged paths are checked as staged, not as they are on disk" {
  conflicted staged.txt
  git add staged.txt
  echo "fixed on disk only" > staged.txt
  run bash "$SCRIPTS/check-conflict-markers.sh" staged.txt
  [ "$status" -eq 1 ]
  assert_output_has "  staged.txt:2:"
}

@test "check-conflict-markers: a marker only in the working tree is not reported for a staged path" {
  echo "clean" > file.txt
  git add file.txt
  conflicted file.txt
  run bash "$SCRIPTS/check-conflict-markers.sh" file.txt
  [ "$status" -eq 0 ]
}

@test "check-conflict-markers: only the named paths are checked" {
  conflicted other.txt
  echo "clean" > mine.txt
  git add other.txt mine.txt
  run bash "$SCRIPTS/check-conflict-markers.sh" mine.txt
  [ "$status" -eq 0 ]
}

@test "check-conflict-markers: a deleted path and no path at all pass" {
  run bash "$SCRIPTS/check-conflict-markers.sh" gone.txt
  [ "$status" -eq 0 ]
  run bash "$SCRIPTS/check-conflict-markers.sh"
  [ "$status" -eq 0 ]
}

@test "check-conflict-markers: a path with a space, or one after -- that starts with a dash, is read as a path" {
  conflicted "a dir/odd name.txt"
  conflicted "./-lead.txt"
  git add -- "a dir/odd name.txt" "-lead.txt"
  run bash "$SCRIPTS/check-conflict-markers.sh" -- "a dir/odd name.txt" "-lead.txt"
  [ "$status" -eq 1 ]
  assert_output_has "  a dir/odd name.txt:2:"
  assert_output_has "  -lead.txt:2:"
}

@test "check-conflict-markers: an unknown option is a usage error" {
  run bash "$SCRIPTS/check-conflict-markers.sh" --nope
  [ "$status" -eq 2 ]
  assert_output_has "usage"
}

@test "check-conflict-markers: git grep failing with 128 fails the check, not passes it" {
  stub git 'exit 128'
  run bash "$SCRIPTS/check-conflict-markers.sh" --tracked
  [ "$status" -eq 3 ]
  assert_output_has "exited 128"
}

@test "check-conflict-markers: git grep failing with 2 is told apart from a usage error" {
  stub git 'if [ "$1" = "rev-parse" ]; then pwd; else exit 2; fi'
  run bash "$SCRIPTS/check-conflict-markers.sh" some.txt
  [ "$status" -eq 3 ]
  assert_output_has "exited 2"
}
