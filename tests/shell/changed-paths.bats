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

@test "changed-paths: a documentation-only change sets docs and leaves code and every area false" {
  write_file docs/page.md
  commit_all docs
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs docs)" = true ]
  [ "$(outputs code)" = false ]
  for name in rust pkl workflows skills deps release scripts package features baseline binary consumer not_doing cli_reference mutation; do
    [ "$(outputs "$name")" = false ]
  done
}

@test "changed-paths: a code change sets code and rust, not docs" {
  write_file src/main.rs
  commit_all code
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs code)" = true ]
  [ "$(outputs rust)" = true ]
  [ "$(outputs docs)" = false ]
  [ "$(outputs pkl)" = false ]
}

@test "changed-paths: a pkl change sets pkl, code and the package gates, not docs or rust" {
  write_file pkl/Config.pkl
  commit_all pkl
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs pkl)" = true ]
  [ "$(outputs code)" = true ]
  [ "$(outputs docs)" = false ]
  [ "$(outputs rust)" = false ]
  [ "$(outputs package)" = true ]
}

@test "changed-paths: each area category is set by a file in that area" {
  write_file action.yml
  commit_all workflow
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs workflows)" = true ]
  [ "$(outputs code)" = true ]
  : > "$GITHUB_OUTPUT"
  base="$(git rev-parse HEAD)"
  write_file skills/demo/SKILL.md
  commit_all skills
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs skills)" = true ]
  [ "$(outputs docs)" = true ]
  base="$(git rev-parse HEAD)"
  : > "$GITHUB_OUTPUT"
  write_file Cargo.toml
  commit_all deps
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs deps)" = true ]
  [ "$(outputs rust)" = true ]
  base="$(git rev-parse HEAD)"
  : > "$GITHUB_OUTPUT"
  write_file dist-workspace.toml
  commit_all release
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs release)" = true ]
  base="$(git rev-parse HEAD)"
  : > "$GITHUB_OUTPUT"
  write_file tools/build.sh
  commit_all script
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs scripts)" = true ]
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

@test "changed-paths: a change to a composite action alone turns every gate on" {
  write_file .github/actions/setup-mise/action.yml
  commit_all action
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs package)" = true ]
  [ "$(outputs features)" = true ]
  [ "$(outputs binary)" = true ]
  [ "$(outputs rust)" = true ]
}

# A list larger than a pipe holds: a `printf | grep -q` under pipefail lost its early match every time (issue #933).
@test "changed-paths: a match at the start of a very long list is still found" {
  local blob long
  write_file Cargo.toml
  blob="$(git hash-object -w Cargo.toml)"
  git update-index --add --cacheinfo "100644,$blob,Cargo.toml"
  long="$(printf 'd%.0s' {1..200})"
  awk -v blob="$blob" -v long="$long" 'BEGIN { for (i = 1; i <= 2000; i++) printf "100644 %s\tdocs/%s/%d.md\n", blob, long, i }' |
    git update-index --index-info
  git commit -q -m large
  run bash "$SCRIPTS/changed-paths.sh" "$base"
  [ "$status" -eq 0 ]
  [ "$(outputs code)" = true ]
  [ "$(outputs rust)" = true ]
  [ "$(outputs deps)" = true ]
  [ "$(outputs release)" = true ]
}
