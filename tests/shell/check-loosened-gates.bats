#!/usr/bin/env bats
# shellcheck disable=SC2016

# The base config holds a one-line `exclude_globs`, a multi-line `exclude_re` with comments, an entry with an escaped
# quote and a `#` inside its string, and a trailing comment with a quoted word: the shapes `.cargo/mutants.toml` has.

setup() {
  load test_helper
  common_setup
  new_repo
  mkdir -p .cargo
  cat > .cargo/mutants.toml << 'EOF'
# A comment with "a quoted word" that is not an entry.
exclude_globs = ["crates/a/**", "crates/b/src/main.rs"]

exclude_re = [
    # Why the first one is excluded, with "quotes" in the comment.
    "one\\.rs:\\d+:\\d+: replace a with b",
    "two\\.rs: replace Ok\\(\"xyzzy\"\\) # not a comment",
    "three\\.rs: replace c", # a trailing comment with "a quoted word"
]
EOF
  commit_all base
  BASE="$(git rev-parse HEAD)"
}

# add_re <entry>: adds <entry>, a TOML string as written, as the last item of exclude_re. The entry goes through the
# environment, because `awk -v` would turn its backslashes into escapes.
add_re() {
  ENTRY="$1" awk '/^]/ && !done { print "    " ENVIRON["ENTRY"] ","; done = 1 } { print }' .cargo/mutants.toml > m.tmp
  mv m.tmp .cargo/mutants.toml
}

@test "check-loosened-gates: passes when nothing changed" {
  git commit -q --allow-empty -m nothing
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 0 ]
}

@test "check-loosened-gates: fails an added exclude_re entry with no Gate-Loosened line, and names it" {
  add_re '"four\\.rs: replace d"'
  commit_all "test: exclude a survivor"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has '+ "four\\.rs: replace d"'
  assert_output_has "Gate-Loosened: <reason>"
  [[ "$output" != *'"one'* ]]
}

@test "check-loosened-gates: passes an added entry when a commit gives the reason, and prints both" {
  add_re '"four\\.rs: replace d"'
  commit_all "$(printf 'test: exclude a survivor\n\nGate-Loosened: no test can reach the Windows branch')"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 0 ]
  assert_output_has '+ "four\\.rs: replace d"'
  assert_output_has "no test can reach the Windows branch"
}

@test "check-loosened-gates: a Gate-Loosened line with no reason does not count" {
  add_re '"four\\.rs: replace d"'
  commit_all "$(printf 'test: exclude a survivor\n\nGate-Loosened:   ')"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has "gives no reason"
}

@test "check-loosened-gates: an entry added to the one-line exclude_globs is caught" {
  awk '{ sub(/"crates\/b\/src\/main.rs"\]/, "\"crates/b/src/main.rs\", \"crates/c/**\"]"); print }' .cargo/mutants.toml > m.tmp
  mv m.tmp .cargo/mutants.toml
  commit_all "test: skip c"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has '+ "crates/c/**"'
}

@test "check-loosened-gates: removing an entry, reordering and editing comments all pass" {
  grep -v 'one\\.rs' .cargo/mutants.toml | sed 's/# Why the first one/# Why a changed comment with "new quotes"/' > m.tmp
  mv m.tmp .cargo/mutants.toml
  awk '{ sub(/\["crates\/a\/\*\*", "crates\/b\/src\/main.rs"\]/, "[\"crates/b/src/main.rs\", \"crates/a/**\"]"); print }' .cargo/mutants.toml > m.tmp
  mv m.tmp .cargo/mutants.toml
  commit_all "test: tighten"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 0 ]
}

@test "check-loosened-gates: an entry with an escaped quote and a # inside is read whole" {
  add_re '"five \"q\" # still in the string"'
  commit_all "test: exclude five"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has '+ "five \"q\" # still in the string"'
  [ "$(printf '%s\n' "$output" | grep -c '^  + ')" -eq 1 ]
}

@test "check-loosened-gates: a quoted word in a trailing comment is not an entry" {
  add_re '"six" # see "the issue"'
  commit_all "test: exclude six"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has '+ "six"'
  [[ "$output" != *'"the issue"'* ]]
}

@test "check-loosened-gates: a single-quoted literal entry is caught" {
  add_re "'seven\\.rs: literal'"
  commit_all "test: exclude seven"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has "+ 'seven\\.rs: literal'"
}

@test "check-loosened-gates: CRLF line endings alone are not a loosening" {
  awk '{ printf "%s\r\n", $0 }' .cargo/mutants.toml > m.tmp
  mv m.tmp .cargo/mutants.toml
  commit_all "chore: crlf"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 0 ]
}

@test "check-loosened-gates: a config new at HEAD with an entry is a loosening" {
  git rm -q .cargo/mutants.toml
  commit_all "chore: drop the config"
  local base
  base="$(git rev-parse HEAD)"
  git checkout -q "$BASE" -- .cargo/mutants.toml
  commit_all "test: bring it back"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$base"
  [ "$status" -eq 1 ]
  assert_output_has '+ "crates/a/**"'
}

@test "check-loosened-gates: no config at either end passes" {
  git rm -q .cargo/mutants.toml
  commit_all "chore: drop the config"
  local base
  base="$(git rev-parse HEAD)"
  git commit -q --allow-empty -m nothing
  run bash "$SCRIPTS/check-loosened-gates.sh" "$base"
  [ "$status" -eq 0 ]
}

@test "check-loosened-gates: a base that is not a commit is a usage error, not a pass" {
  run bash "$SCRIPTS/check-loosened-gates.sh" 0000000000000000000000000000000000000000
  [ "$status" -eq 2 ]
  assert_output_has "not a commit"
}

@test "check-loosened-gates: no base is a usage error" {
  run bash "$SCRIPTS/check-loosened-gates.sh"
  [ "$status" -eq 2 ]
  assert_output_has "usage"
}

# A tool that fails must not read as "nothing was added": each of these branches adds an entry with no reason (#943).

# loosen: a branch the check must fail when it can compare.
loosen() {
  add_re '"four\\.rs: replace d"'
  commit_all "test: exclude a survivor"
}

@test "check-loosened-gates: fails when the working folder cannot be made" {
  loosen
  stub mktemp 'exit 1'
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 2 ]
  assert_output_has "nothing was compared"
}

@test "check-loosened-gates: fails when the lists cannot be written" {
  loosen
  stub mktemp 'echo "$STUB_DIR/no-such-folder"'
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 2 ]
  assert_output_has "nothing was compared"
}

@test "check-loosened-gates: fails when the comparison fails" {
  loosen
  stub comm 'exit 1'
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 2 ]
  assert_output_has "nothing was compared"
}

@test "check-loosened-gates: fails when the config of a commit cannot be read" {
  local blob
  blob="$(git rev-parse "$BASE:.cargo/mutants.toml")"
  loosen
  rm -f ".git/objects/${blob:0:2}/${blob:2}"
  run bash "$SCRIPTS/check-loosened-gates.sh" "$BASE"
  [ "$status" -eq 2 ]
  assert_output_has "nothing was compared"
}
