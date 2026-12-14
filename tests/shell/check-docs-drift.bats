#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  new_repo
  write_file docs/a.md
  write_file docs/b.md
  write_file src/a/x.rs
  write_file src/b/deep/y.rs
  printf '%s\n' '# the map' 'docs/a.md src/a/*.rs # a comment' 'docs/b.md src/b/**/*.rs' > map.txt
  commit_all base
  BASE="$(git rev-parse HEAD)"
}

@test "check-docs-drift: passes when the source changed and so did its page" {
  echo more >> src/a/x.rs
  echo more >> docs/a.md
  commit_all both
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 0 ]
  assert_output_has "No mapped source changed without its page (2 pages checked)."
}

@test "check-docs-drift: fails when the source changed and its page did not, and names both" {
  echo more >> src/a/x.rs
  commit_all source
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "::error::The source below changed, and the page that describes it did not"
  assert_output_has "docs/a.md: src/a/x.rs"
  [[ "$output" != *"docs/b.md:"* ]]
}

@test "check-docs-drift: ** crosses folders and * does not" {
  echo more >> src/b/deep/y.rs
  commit_all deep
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "docs/b.md: src/b/deep/y.rs"
  write_file src/a/sub/z.rs
  git reset -q --hard "$BASE"
  write_file src/a/sub/z.rs
  commit_all nested
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 0 ]
}

@test "check-docs-drift: **/ also matches no folder at all" {
  # `src/b/deep/y.rs` is already in the checkout: the glob `src/b/**/*.rs` must still be read as a glob, not expanded against it (#251).
  write_file src/b/top.rs
  commit_all top
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "docs/b.md: src/b/top.rs"
}

@test "check-docs-drift: a Docs-Not-Needed trailer with a reason opts out" {
  echo more >> src/a/x.rs
  git add -A
  git commit -q -m "refactor: rename" -m "Docs-Not-Needed: a rename with no visible effect"
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 0 ]
  assert_output_has "Docs-Not-Needed: a rename with no visible effect"
}

@test "check-docs-drift: a Docs-Not-Needed trailer without a reason does not opt out" {
  echo more >> src/a/x.rs
  git add -A
  git commit -q -m "refactor: rename" -m "Docs-Not-Needed:"
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "A Docs-Not-Needed trailer needs a reason"
}

@test "check-docs-drift: the docs-not-needed label opts out" {
  echo more >> src/a/x.rs
  commit_all source
  DOCS_NOT_NEEDED_LABEL=true run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 0 ]
  assert_output_has "The docs-not-needed label is set."
}

@test "check-docs-drift: a Dependabot or Renovate pull request is skipped" {
  echo more >> src/a/x.rs
  commit_all source
  for bot in 'dependabot[bot]' 'renovate[bot]'; do
    PR_AUTHOR="$bot" run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
    [ "$status" -eq 0 ]
    assert_output_has "only moves versions or pins"
  done
}

@test "check-docs-drift: another author is not skipped" {
  echo more >> src/a/x.rs
  commit_all source
  PR_AUTHOR='someone' run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" map.txt
  [ "$status" -eq 1 ]
}

@test "check-docs-drift: an empty or all-zero base only validates the map" {
  run bash "$SCRIPTS/check-docs-drift.sh" "" map.txt
  [ "$status" -eq 0 ]
  assert_output_has "The map is valid (2 pages)."
  run bash "$SCRIPTS/check-docs-drift.sh" 0000000000000000000000000000000000000000 map.txt
  [ "$status" -eq 0 ]
}

@test "check-docs-drift: a map that names a page that does not exist fails whatever the diff holds" {
  echo 'docs/gone.md src/a/*.rs' >> map.txt
  run bash "$SCRIPTS/check-docs-drift.sh" "" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "the page docs/gone.md does not exist"
}

@test "check-docs-drift: a map line with no glob fails" {
  echo 'docs/a.md' > map.txt
  run bash "$SCRIPTS/check-docs-drift.sh" "" map.txt
  [ "$status" -eq 1 ]
  assert_output_has "docs/a.md has no source glob after it."
}

@test "check-docs-drift: fails when the map file is missing" {
  run bash "$SCRIPTS/check-docs-drift.sh" "$BASE" nowhere.txt
  [ "$status" -eq 1 ]
  assert_output_has "nowhere.txt does not exist"
}
