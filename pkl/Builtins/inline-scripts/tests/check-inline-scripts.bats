#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
}

# needs_real_yq: the parse tests need mikefarah yq v4, which GitHub-hosted runners have. A machine without it skips them here and still
# runs the guard test below, which stubs the wrong yq.
needs_real_yq() {
  yq --version 2>&1 | grep -q mikefarah || skip "needs mikefarah yq v4 on PATH"
}

# workflow <file> <run lines>: a workflow with one step whose `run:` block holds the given lines.
workflow() {
  local file="$1"
  shift
  mkdir -p "$(dirname "$file")"
  {
    printf 'name: t\njobs:\n  j:\n    steps:\n      - run: |\n'
    printf '          %s\n' "$@"
  } > "$file"
}

lines() { seq 1 "$1" | sed 's/^/echo /'; }

@test "check-inline-scripts: passes a run block at the limit" {
  needs_real_yq
  mapfile -t body < <(lines 15)
  workflow ok.yml "${body[@]}"
  run bash "$SCRIPTS/check-inline-scripts.sh" ok.yml
  [ "$status" -eq 0 ]
  assert_output_has "No run block exceeds 15 lines of code."
}

@test "check-inline-scripts: fails a run block over the limit and names the file and the first line" {
  needs_real_yq
  mapfile -t body < <(lines 16)
  workflow long.yml "${body[@]}"
  run bash "$SCRIPTS/check-inline-scripts.sh" long.yml
  [ "$status" -eq 1 ]
  assert_output_has "::error file=long.yml::A run block has 16 lines of code (limit 15), starting \"echo 1\"."
}

@test "check-inline-scripts: blank and comment lines do not count" {
  needs_real_yq
  mapfile -t body < <(lines 15)
  workflow commented.yml "${body[@]}" "# a comment" ""
  run bash "$SCRIPTS/check-inline-scripts.sh" commented.yml
  [ "$status" -eq 0 ]
}

@test "check-inline-scripts: a block with an inline-ok line opts out" {
  needs_real_yq
  mapfile -t body < <(lines 20)
  workflow optout.yml "# inline-ok: it is a table" "${body[@]}"
  run bash "$SCRIPTS/check-inline-scripts.sh" optout.yml
  [ "$status" -eq 0 ]
}

@test "check-inline-scripts: INLINE_MAX changes the limit" {
  needs_real_yq
  mapfile -t body < <(lines 5)
  workflow five.yml "${body[@]}"
  INLINE_MAX=4 run bash "$SCRIPTS/check-inline-scripts.sh" five.yml
  [ "$status" -eq 1 ]
  assert_output_has "5 lines of code (limit 4)"
}

@test "check-inline-scripts: checks .github/workflows and the composite actions when given no file" {
  needs_real_yq
  mapfile -t body < <(lines 16)
  workflow .github/workflows/w.yml "${body[@]}"
  run bash "$SCRIPTS/check-inline-scripts.sh"
  [ "$status" -eq 1 ]
  assert_output_has "file=.github/workflows/w.yml"
}

@test "check-inline-scripts: exits 2 when yq cannot parse the file" {
  needs_real_yq
  printf 'a: [unclosed\n' > bad.yml
  run bash "$SCRIPTS/check-inline-scripts.sh" bad.yml
  [ "$status" -eq 2 ]
  assert_output_has "::error file=bad.yml::yq could not parse the file."
}

@test "check-inline-scripts: exits 2 when yq is not mikefarah's, instead of passing on a broken parse" {
  stub yq 'echo "yq 3.4.1 (python wrapper around jq)"'
  workflow ok.yml 'echo hi'
  run bash "$SCRIPTS/check-inline-scripts.sh" ok.yml
  [ "$status" -eq 2 ]
  assert_output_has "needs mikefarah yq v4 on PATH"
}
