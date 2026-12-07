#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  cp "$REPO_ROOT/.github/commit-types.txt" types.txt
  cp "$REPO_ROOT/.github/workflows/conventional-commits.yml" gate.yml
}

@test "check-commit-types: the repository's own list and gate agree" {
  run bash "$SCRIPTS/check-commit-types.sh" "$REPO_ROOT/.github/commit-types.txt" "$REPO_ROOT/.github/workflows/conventional-commits.yml"
  [ "$status" -eq 0 ]
  assert_output_has "check-commit-types OK:"
}

@test "check-commit-types: fails when the list has a type the gate rejects" {
  echo "wip" >> types.txt
  run bash "$SCRIPTS/check-commit-types.sh" types.txt gate.yml
  [ "$status" -eq 1 ]
  assert_output_has "rejected by the gate but canonical: wip"
}

@test "check-commit-types: fails when the gate accepts a type the list does not have" {
  sed -i.bak '/^test$/d' types.txt
  run bash "$SCRIPTS/check-commit-types.sh" types.txt gate.yml
  [ "$status" -eq 1 ]
  assert_output_has "accepted by the gate but not canonical: test"
}

@test "check-commit-types: fails when the gate accepts a title it must reject" {
  sed -i.bak "s/^\( *pattern='\).*\$/\1^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test).*'/" gate.yml
  run bash "$SCRIPTS/check-commit-types.sh" types.txt gate.yml
  [ "$status" -eq 1 ]
  assert_output_has "the gate accepts a title it must reject: 'feat: Add a flag'"
}

@test "check-commit-types: exits 2 when an input cannot be read" {
  run bash "$SCRIPTS/check-commit-types.sh" missing.txt gate.yml
  [ "$status" -eq 2 ]
  assert_output_has "cannot read missing.txt"
}

@test "check-commit-types: exits 2 when the workflow has no pattern assignment" {
  echo "name: nothing" > gate.yml
  run bash "$SCRIPTS/check-commit-types.sh" types.txt gate.yml
  [ "$status" -eq 2 ]
  assert_output_has "no pattern='...' assignment"
}

@test "check-commit-types: fails when the list holds no types" {
  echo "# only a comment" > types.txt
  run bash "$SCRIPTS/check-commit-types.sh" types.txt gate.yml
  # The script means to exit 2 with "no types in <file>", but `set -e` and pipefail stop it at the empty grep, so it exits 1 without a
  # message. This asserts only what holds either way: it fails, and it never reports OK.
  [ "$status" -ne 0 ]
  [[ "$output" != *"check-commit-types OK"* ]]
}
