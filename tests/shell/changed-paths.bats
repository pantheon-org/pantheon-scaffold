#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  new_repo
  base="$(git rev-parse HEAD)"
}

# outputs <name>: the value the script wrote for <name> to $GITHUB_OUTPUT.
outputs() { sed -n "s/^$1=//p" "$GITHUB_OUTPUT"; }

@test "changed-paths: a documentation-only change turns every gate off" {
  write_file docs/page.md
  commit_all docs
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs package)" = false ]
  [ "$(outputs features)" = false ]
  [ "$(outputs baseline)" = false ]
  [ "$(outputs binary)" = false ]
}

@test "changed-paths: a change under crates/ turns on features, baseline and binary but not package" {
  write_file crates/scaffold-core/src/lib.rs
  commit_all rust
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs package)" = false ]
  [ "$(outputs features)" = true ]
  [ "$(outputs baseline)" = true ]
  [ "$(outputs binary)" = true ]
}

@test "changed-paths: a change to the release configuration turns on binary only" {
  write_file dist-workspace.toml
  commit_all dist
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs binary)" = true ]
  [ "$(outputs package)" = false ]
  [ "$(outputs features)" = false ]
  [ "$(outputs baseline)" = false ]
}

@test "changed-paths: a change under pkl/ turns on package, features and baseline but not binary" {
  write_file pkl/Config.pkl
  commit_all pkl
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs package)" = true ]
  [ "$(outputs features)" = true ]
  [ "$(outputs baseline)" = true ]
  [ "$(outputs binary)" = false ]
}

@test "changed-paths: a change to a workflow or a script turns every gate on" {
  write_file .github/scripts/anything.sh
  commit_all script
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs package)" = true ]
  [ "$(outputs features)" = true ]
  [ "$(outputs baseline)" = true ]
  [ "$(outputs binary)" = true ]
}

@test "changed-paths: an empty base or a new branch's all-zero base judges every file" {
  write_file crates/scaffold-core/src/lib.rs
  commit_all rust
  run bash "$SCRIPTS/changed-paths.sh" ""
  [ "$status" -eq 0 ]
  [ "$(outputs binary)" = true ]
  : > "$GITHUB_OUTPUT"
  run bash "$SCRIPTS/changed-paths.sh" 0000000000000000000000000000000000000000
  [ "$status" -eq 0 ]
  [ "$(outputs binary)" = true ]
  [ "$(outputs package)" = false ]
}

@test "changed-paths: fails on a base commit that does not exist" {
  run bash "$SCRIPTS/changed-paths.sh" deadbeefdeadbeefdeadbeefdeadbeefdeadbeef
  [ "$status" -ne 0 ]
}

@test "changed-paths: fails outside a git repository" {
  cd "$BATS_TEST_TMPDIR"
  run bash "$SCRIPTS/changed-paths.sh" ""
  [ "$status" -ne 0 ]
}
