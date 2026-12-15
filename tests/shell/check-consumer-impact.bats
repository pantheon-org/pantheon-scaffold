#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  new_repo
  write_file pkl/Builtins/x/Builtin.pkl
  write_file crates/scaffold-core/src/a.rs
  write_file docs/a.md
  commit_all base
  BASE="$(git rev-parse HEAD)"
  export PR_AUTHOR=thoroc
}

@test "check-consumer-impact: passes when nothing a consumer receives changed" {
  echo more >> docs/a.md
  commit_all docs
  PR_BODY='## What' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 0 ]
  assert_output_has "No package or runner source changed"
}

@test "check-consumer-impact: fails a package change whose description has no Consumer-Impact line, and names the files" {
  echo more >> pkl/Builtins/x/Builtin.pkl
  commit_all pkl
  PR_BODY=$'## What\n\nA change.' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has "::error::"
  assert_output_has "Consumer-Impact:"
  assert_output_has "pkl/Builtins/x/Builtin.pkl"
}

@test "check-consumer-impact: a runner change needs the line too" {
  echo more >> crates/scaffold-core/src/a.rs
  commit_all core
  PR_BODY='' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 1 ]
  assert_output_has "crates/scaffold-core/src/a.rs"
}

@test "check-consumer-impact: passes with a Consumer-Impact line, written as prose or as code" {
  echo more >> pkl/Builtins/x/Builtin.pkl
  commit_all pkl
  PR_BODY=$'## Notes\n\n`Consumer-Impact: none: renames a local variable`' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 0 ]
  assert_output_has "none: renames a local variable"
  PR_BODY=$'## Notes\n- Consumer-Impact: #388' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 0 ]
}

@test "check-consumer-impact: an empty Consumer-Impact line is not an answer" {
  echo more >> pkl/Builtins/x/Builtin.pkl
  commit_all pkl
  PR_BODY=$'Consumer-Impact:   \n' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 1 ]
}

@test "check-consumer-impact: a bot's pull request is skipped" {
  echo more >> pkl/Builtins/x/Builtin.pkl
  commit_all pkl
  PR_AUTHOR='release-please[bot]' PR_BODY='' run bash "$SCRIPTS/check-consumer-impact.sh" "$BASE"
  [ "$status" -eq 0 ]
  assert_output_has "skipped"
}

@test "check-consumer-impact: no base means nothing to compare" {
  PR_BODY='' run bash "$SCRIPTS/check-consumer-impact.sh" ""
  [ "$status" -eq 0 ]
}
