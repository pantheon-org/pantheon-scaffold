#!/usr/bin/env bats
# shellcheck disable=SC2016

load test_helper

setup() {
  common_setup
  unset CLAUDECODE OPENCODE OPENCODE_SESSION_ID
  export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
  git init -q -b main "$BATS_TEST_TMPDIR/origin"
  cd "$BATS_TEST_TMPDIR/origin" || return 1
  mkdir -p .github/scripts .scaffold
  cp "$SCRIPTS/check-agent-policy.sh" .github/scripts/
  printf 'label ok-label\npath .github/*\n' > .scaffold/agent-policy.conf
  git add -A && git commit -qm base
  git checkout -qb topic
  echo change > "${CHANGE:-.github/x}" && git add -A && git commit -qm change
  head=$(git rev-parse HEAD)
  git update-ref refs/pull/5/head HEAD
  git checkout -q main
  git clone -q "$BATS_TEST_TMPDIR/origin" "$BATS_TEST_TMPDIR/work"
  cd "$BATS_TEST_TMPDIR/work" || return 1
  pull "$head"
  stub gh 'case "$*" in
    *"pulls/5"*) cat "$STUB_DIR/pull.json" ;;
    *"-X POST"* | *"-X DELETE"*) ;;
    *) exit 9 ;;
  esac'
}

pull() { jq -n --arg sha "$1" --argjson labels "${2:-[]}" '{state: "open", head: {sha: $sha}, base: {ref: "main"}, labels: $labels}' > "$STUB_DIR/pull.json"; }
approve() { run bash "$SCRIPTS/approve-pr.sh" "$@"; }

@test "approve-pr: prints what is flagged, then adds the label on y" {
  approve 5 <<<y
  [ "$status" -eq 0 ]
  assert_output_has "flag path .github/x"
  assert_called "-X POST repos/{owner}/{repo}/issues/5/labels -f labels[]=ok-label"
}

@test "approve-pr: adds nothing without a y" {
  approve 5 <<<""
  [ "$status" -eq 1 ]
  refute_called "-X POST"
}

@test "approve-pr: takes the label off first when it is already there, so the gate sees it added" {
  pull "$(git -C "$BATS_TEST_TMPDIR/origin" rev-parse refs/pull/5/head)" '[{"name":"ok-label"}]'
  approve 5 <<<y
  [ "$status" -eq 0 ]
  assert_called "-X DELETE repos/{owner}/{repo}/issues/5/labels/ok-label"
}

@test "approve-pr: refuses a head other than the one it read" {
  pull 0000000000000000000000000000000000000000
  approve 5 <<<y
  [ "$status" -eq 1 ]
  refute_called "-X POST"
}

@test "approve-pr: adds nothing where nothing is flagged" {
  cd "$BATS_TEST_TMPDIR/origin" || return 1
  printf 'label ok-label\npath nothing/*\n' > .scaffold/agent-policy.conf
  git commit -qam policy
  cd "$BATS_TEST_TMPDIR/work" || return 1
  approve 5 <<<y
  [ "$status" -eq 0 ]
  assert_output_has "Nothing is flagged"
  refute_called "-X POST"
}

@test "approve-pr: refuses inside an agent session" {
  CLAUDECODE=1 approve 5 <<<y
  [ "$status" -eq 1 ]
  refute_called "-X POST"
}

@test "approve-pr: wants a pull request number" {
  approve abc
  [ "$status" -eq 2 ]
}

@test "approve-pr: --apply prints what is flagged, then adds the label without asking" {
  approve 5 --apply < /dev/null
  [ "$status" -eq 0 ]
  assert_output_has "flag path .github/x"
  [ "${output#*'[y/N]'}" = "$output" ]
  assert_called "-X POST repos/{owner}/{repo}/issues/5/labels -f labels[]=ok-label"
}

@test "approve-pr: takes --apply before the number too" {
  approve --apply 5 < /dev/null
  [ "$status" -eq 0 ]
  assert_called "-X POST"
}

@test "approve-pr: --apply still refuses inside an agent session" {
  CLAUDECODE=1 approve 5 --apply < /dev/null
  [ "$status" -eq 1 ]
  refute_called "-X POST"
}

@test "approve-pr: --apply still refuses a head other than the one it read" {
  pull 0000000000000000000000000000000000000000
  approve 5 --apply < /dev/null
  [ "$status" -eq 1 ]
  refute_called "-X POST"
}

@test "approve-pr: --apply adds nothing where nothing is flagged" {
  cd "$BATS_TEST_TMPDIR/origin" || return 1
  printf 'label ok-label\npath nothing/*\n' > .scaffold/agent-policy.conf
  git commit -qam policy
  cd "$BATS_TEST_TMPDIR/work" || return 1
  approve 5 --apply < /dev/null
  [ "$status" -eq 0 ]
  refute_called "-X POST"
}

@test "approve-pr: refuses --apply without a number, twice, and any other flag" {
  local args
  for args in "--apply" "5 --apply --apply" "5 --yes" "5 6"; do
    # shellcheck disable=SC2086 # one argument per word
    approve $args < /dev/null
    [ "$status" -eq 2 ]
  done
  refute_called "-X POST"
}
