#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  stub gh ':'
}

@test "sync-labels: creates each label with its colour and description, skipping comments and blank lines" {
  printf '%s\n' '# name|color|description' '' 'bug|d73a4a|Something is broken' 'docs|0075ca|Documentation' > labels.txt
  run bash "$SCRIPTS/sync-labels.sh" labels.txt
  [ "$status" -eq 0 ]
  assert_called "gh label create bug --color d73a4a --description Something is broken --force"
  assert_called "gh label create docs --color 0075ca --description Documentation --force"
  [ "$(wc -l < "$CALLS_LOG" | tr -d ' ')" -eq 2 ]
}

@test "sync-labels: reads .github/labels.txt when no file is given" {
  write_file .github/labels.txt 'ci|ededed|CI'
  run bash "$SCRIPTS/sync-labels.sh"
  [ "$status" -eq 0 ]
  assert_called "gh label create ci --color ededed"
}

@test "sync-labels: fails when gh fails, and stops at that label" {
  printf '%s\n' 'one|111111|First' 'two|222222|Second' > labels.txt
  stub gh 'exit 1'
  run bash "$SCRIPTS/sync-labels.sh" labels.txt
  [ "$status" -ne 0 ]
  assert_called "gh label create one"
  refute_called "gh label create two"
}

@test "sync-labels: fails when the label file is missing" {
  run bash "$SCRIPTS/sync-labels.sh" nowhere.txt
  [ "$status" -ne 0 ]
  [ ! -s "$CALLS_LOG" ]
}

@test "sync-labels: deletes every retired label, and ignores one that is already gone" {
  write_file .github/labels.txt 'keep|111111|Kept'
  write_file .github/labels.retired.txt $'# retired\n\npriority: now\nbug'
  stub gh 'case "$*" in *"label delete bug"*) echo "label not found" >&2; exit 1 ;; esac'
  run bash "$SCRIPTS/sync-labels.sh"
  [ "$status" -eq 0 ]
  assert_called "gh label delete priority: now --yes"
  assert_called "gh label delete bug --yes"
}

@test "sync-labels: fails when a retired label cannot be deleted for another reason" {
  write_file .github/labels.txt 'keep|111111|Kept'
  write_file .github/labels.retired.txt 'bug'
  stub gh 'case "$*" in *"label delete"*) echo "Resource not accessible by integration" >&2; exit 1 ;; esac'
  run bash "$SCRIPTS/sync-labels.sh"
  [ "$status" -ne 0 ]
  assert_output_has "Resource not accessible by integration"
}
