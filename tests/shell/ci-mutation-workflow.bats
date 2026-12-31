#!/usr/bin/env bats
# shellcheck disable=SC2016
#
# Reads .github/workflows/ci-mutation.yml, the nightly run of every mutant (ADR-0103), and runs its time warning as the runner would.

setup() {
  load test_helper
  common_setup
  WORKFLOW="$REPO_ROOT/.github/workflows/ci-mutation.yml"
  yq --version 2> /dev/null | grep -q mikefarah || skip "mikefarah yq is not installed"
}

# warn <minutes since the start>: the step that warns, taken from the workflow.
warn() {
  yq '.jobs.shard.steps[] | select(.name == "Warn when the shard nears its limit") | .run' "$WORKFLOW" > "$BATS_TEST_TMPDIR/warn.sh"
  grep -q . "$BATS_TEST_TMPDIR/warn.sh"
  LIMIT_MINUTES="$(yq '.jobs.shard.env.LIMIT_MINUTES' "$WORKFLOW")" STARTED="$(($(date +%s) - $1 * 60))" SHARD=3 SHARDS=12 \
    run bash -e "$BATS_TEST_TMPDIR/warn.sh"
}

@test "ci-mutation: the shards are numbered from 0 with none missing, so every mutant runs" {
  run yq -o=json -I=0 '.jobs.shard.strategy.matrix.shard' "$WORKFLOW"
  [ "$output" = "$(jq -nc --argjson n "$(jq length <<< "$output")" '[range($n)]')" ]
  [ "$(jq length <<< "$output")" -gt 1 ]
}

@test "ci-mutation: the shard count comes from the matrix and is written nowhere else" {
  [ "$(yq '.jobs.shard.env.SHARDS' "$WORKFLOW")" = '${{ strategy.job-total }}' ]
  [ "$(yq '.jobs.shard.name' "$WORKFLOW")" = 'Mutation shard ${{ matrix.shard }}/${{ strategy.job-total }}' ]
  [ "$(grep -c -- '--shard "$SHARD/$SHARDS" --sharding round-robin' "$WORKFLOW")" -eq 2 ]
}

@test "ci-mutation: the warning measures against the limit that stops the job" {
  [ "$(yq '.jobs.shard.env.LIMIT_MINUTES' "$WORKFLOW")" = "$(yq '.jobs.shard.timeout-minutes' "$WORKFLOW")" ]
}

@test "ci-mutation: a shard with time to spare says how long it took and does not warn" {
  warn 60
  [ "$status" -eq 0 ]
  [[ "$output" != *"::warning"* ]]
  assert_file_has "$GITHUB_STEP_SUMMARY" "Shard 3/12 took 60 of its 90 minutes"
}

@test "ci-mutation: a shard past three quarters of its limit warns and still passes" {
  warn 68
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Mutation shard 3/12 nears its limit::It took 68 of its 90 minutes"
  assert_file_has "$GITHUB_STEP_SUMMARY" "Shard 3/12 took 68 of its 90 minutes"
}
