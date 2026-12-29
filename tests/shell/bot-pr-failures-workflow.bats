#!/usr/bin/env bats
# shellcheck disable=SC2016
#
# Checks .github/workflows/repo-bot-pr-failures.yml, and the trigger that starts its sweep, rather than a script (#717): that it watches every workflow that runs on a
# pull request, and that each job holds only the token scopes its part needs, so the job that reads log text can write nothing.

bats_require_minimum_version 1.5.0

setup() {
  load test_helper
  command -v yq > /dev/null || skip "yq is not installed"
  WORKFLOWS="$REPO_ROOT/.github/workflows"
  WORKFLOW="$WORKFLOWS/repo-bot-pr-failures.yml"
  TRIGGER="$WORKFLOWS/pr-bot-closed-trigger.yml"
}

# triggers <file>: one trigger name per line, whether `on` is a map, a list or a single string.
triggers() {
  yq '.on | (select(tag == "!!map") | keys | .[]), (select(tag == "!!seq") | .[]), (select(tag == "!!str"))' "$1"
}

# permissions <job>: the job's permissions as sorted compact JSON.
permissions() {
  yq -o=json ".jobs.\"$1\".permissions" "$WORKFLOW" | jq -cS .
}

@test "bot-pr-failures workflow: watches exactly the workflows that run on a pull request" {
  [ -f "$WORKFLOW" ]
  expected="$(for f in "$WORKFLOWS"/*.yml; do
    [ "$f" = "$WORKFLOW" ] && continue
    if triggers "$f" | grep -qx pull_request; then yq '.name' "$f"; fi
  done | sort)"
  watched="$(yq '.on.workflow_run.workflows[]' "$WORKFLOW" | sort)"
  [ -n "$expected" ]
  if [ "$watched" != "$expected" ]; then
    diff <(echo "$expected") <(echo "$watched") >&2 || true
    echo "the workflow_run list of repo-bot-pr-failures.yml must name every workflow with a pull_request trigger" >&2
    return 1
  fi
}

@test "bot-pr-failures workflow: listens for completed runs, a daily sweep and a dry run by hand" {
  [ "$(yq '.on.workflow_run.types | join(",")' "$WORKFLOW")" = "completed" ]
  [ "$(yq '.on.schedule | length' "$WORKFLOW")" = "1" ]
  [ "$(yq '.on.workflow_dispatch.inputs.run_id.required' "$WORKFLOW")" = "true" ]
  [ "$(yq -o=json '.permissions' "$WORKFLOW" | jq -c .)" = "{}" ]
}

@test "bot-pr-failures workflow: the job that reads logs can write nothing" {
  [ "$(permissions gather)" = '{"actions":"read","contents":"read","pull-requests":"read"}' ]
  [ "$(permissions dry-run)" = '{"actions":"read","contents":"read","pull-requests":"read"}' ]
}

@test "bot-pr-failures workflow: only the jobs that file or close an issue may write issues" {
  [ "$(permissions file)" = '{"contents":"read","issues":"write"}' ]
  [ "$(permissions close-on-green)" = '{"actions":"read","contents":"read","issues":"write","pull-requests":"read"}' ]
  [ "$(permissions close-on-closed)" = '{"contents":"read","issues":"write","pull-requests":"read"}' ]
}

@test "bot-pr-failures workflow: checks out only the scripts from main, without credentials" {
  checkouts="$(yq -o=json '[.jobs[].steps[] | select(.uses // "" | test("^actions/checkout@"))]' "$WORKFLOW")"
  [ "$(jq 'length' <<< "$checkouts")" -gt 0 ]
  [ "$(jq '[.[] | select(.with.ref != "main" or .with["persist-credentials"] != false or .with["sparse-checkout"] != ".github/scripts")] | length' <<< "$checkouts")" -eq 0 ]
}

@test "bot-pr-failures workflow: the kill switch skips every job" {
  [ "$(yq '[.jobs[] | select((.if // "") | contains("vars.BOT_PR_ISSUES != '\''off'\''") | not)] | length' "$WORKFLOW")" -eq 0 ]
}

@test "bot-pr-failures workflow: reads a cancelled run, because fail-fast cancels a red one (#935)" {
  run yq '.jobs.gather.if' "$WORKFLOW"
  [[ "$output" == *'["failure","timed_out","startup_failure","cancelled"]'* ]]
}

# GitHub refuses pull_request_target on this public repository: every run ends startup_failure with no jobs (#951).
@test "bot-pr-failures workflow: no trigger of this workflow or its closed trigger is pull_request_target (#951)" {
  run ! grep -qx pull_request_target <(triggers "$WORKFLOW")
  run ! grep -qx pull_request_target <(triggers "$TRIGGER")
}

@test "bot-pr-failures workflow: a closed bot pull request starts the sweep, through a trigger that can do nothing (#951)" {
  [ "$(yq '.on.pull_request.types | join(",")' "$TRIGGER")" = "closed" ]
  [ "$(yq -o=json '.permissions' "$TRIGGER" | jq -c .)" = "{}" ]
  [ "$(yq '[.jobs[].steps[] | select(has("uses"))] | length' "$TRIGGER")" -eq 0 ]
  name="$(yq '.name' "$TRIGGER")"
  [[ "$(yq '.jobs.start.if' "$TRIGGER")" == *"github.event.pull_request.user.type == 'Bot'"* ]]
  [[ "$(yq '.jobs.close-on-closed.if' "$WORKFLOW")" == *"github.event.workflow_run.name == '$name' && github.event.workflow_run.conclusion == 'success'"* ]]
  [[ "$(yq '.jobs.gather.if' "$WORKFLOW")" == *"github.event.workflow_run.name != '$name'"* ]]
  [[ "$(yq '.jobs.close-on-green.if' "$WORKFLOW")" == *"github.event.workflow_run.name != '$name'"* ]]
}
