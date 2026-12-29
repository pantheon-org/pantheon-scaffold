#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  cd "$BATS_TEST_TMPDIR" || return 1
  export GH_REPO=org/repo PR_NUMBER=5 HEAD_SHA=abcdef1234567890 WORKFLOWS="analysis,Secret scan"
  export TOOLS='{"ctxharness":{"hint":"the agent docs name something that no longer holds","report":true}}'
  pull "Body text."
  echo '{"workflow_runs":[{"id":1,"name":"analysis","run_number":1,"event":"pull_request"},{"id":2,"name":"Secret scan","run_number":1,"event":"pull_request_target"},{"id":3,"name":"mine","run_number":1,"event":"pull_request"},{"id":4,"name":"analysis","run_number":9,"event":"push"}]}' > runs.json
  jobs 1 '{"name":"ctxharness","status":"completed","conclusion":"success","html_url":"u/runs/1/job/11"},{"name":"Changed paths","status":"completed","conclusion":"success","html_url":"u/c"},{"name":"zizmor","status":"completed","conclusion":"skipped","html_url":"u/z"}'
  jobs 2 '{"name":"betterleaks","status":"completed","conclusion":"success","html_url":"u/runs/2/job/22"}'
  echo '{"statuses":[]}' > status.json
  stub gh 'case "$*" in
    */commits/*/status*) cat "$BATS_TEST_TMPDIR/status.json" ;;
    */commits/*/pulls*) echo 5 ;;
    *"-X PATCH"*) for a in "$@"; do case "$a" in body=@*) cp "${a#body=@}" "$BATS_TEST_TMPDIR/written" ;; esac; done ;;
    */pulls/*) cat "$BATS_TEST_TMPDIR/pull.json" ;;
    */actions/runs\?*) cat "$BATS_TEST_TMPDIR/runs.json" ;;
    */runs/1/jobs*) cat "$BATS_TEST_TMPDIR/jobs1.json" ;;
    */runs/2/jobs*) cat "$BATS_TEST_TMPDIR/jobs2.json" ;;
    *) exit 1 ;;
  esac'
}

# pull <body> [branch]: the pull request as the API returns it.
pull() { jq -cn --arg body "$1" --arg ref "${2:-topic}" '{body: $body, head: {sha: "abcdef1234567890", ref: $ref}}' > "$BATS_TEST_TMPDIR/pull.json"; }
jobs() { echo "{\"jobs\":[$2]}" > "$BATS_TEST_TMPDIR/jobs$1.json"; }
written() { cat "$BATS_TEST_TMPDIR/written"; }
failing() { jobs 2 '{"name":"betterleaks","status":"completed","conclusion":"failure","html_url":"u/runs/2/job/22"}'; }
flagged() { jobs 1 '{"name":"ctxharness","status":"completed","conclusion":"success","html_url":"u/runs/1/job/11","steps":[{"name":"Needs a look","conclusion":"success"}]}'; }
old_notice=$'Body text.\n\n<!-- checks-notice:start -->\n## Checks: 1 failed\n<!-- checks-notice:end -->'

@test "checks summary: a green pull request is left alone" {
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  refute_called "-X PATCH"
}

@test "checks summary: a failed check is named under the description, and passing ones are only counted" {
  failing
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  [[ "$(written)" == "Body text."* ]]
  [[ "$(written)" == *"<!-- checks-notice:start -->"*"## Checks: 1 failed"*"- ❌ [betterleaks](u/runs/2/job/22)"*"1 other passed. Commit abcdef123456."*"<!-- checks-notice:end -->" ]]
  [[ "$(written)" != *ctxharness* ]]
}

@test "checks summary: a passing job that ran its needs-a-look step is listed with its hint and links the run report" {
  flagged
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == *"## Checks: 1 needs a look"*"- ⚠️ [ctxharness](u/runs/1): the agent docs name something that no longer holds"* ]]
}

@test "checks summary: a job that needs a look says so in its own words, and in the usual ones when it failed" {
  local tools='{"Scaffold check":{"hint":"run render","look":"it passed with warnings","report":true}}'
  jobs 1 '{"name":"Scaffold check","status":"completed","conclusion":"success","html_url":"u/runs/1/job/11","steps":[{"name":"Needs a look","conclusion":"success"}]}'
  TOOLS="$tools" run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == *"- ⚠️ [Scaffold check](u/runs/1): it passed with warnings"* ]]
  jobs 1 '{"name":"Scaffold check","status":"completed","conclusion":"failure","html_url":"u/runs/1/job/11"}'
  TOOLS="$tools" run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == *"- ❌ [Scaffold check](u/runs/1): run render"* ]]
}

@test "checks summary: replaces its earlier notice and keeps what a person wrote around it" {
  pull "$old_notice"$'\n\nAdded later.'
  failing
  flagged
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == "Body text."*"Added later."*"## Checks: 1 failed, 1 needs a look"* ]]
  [ "$(grep -c 'checks-notice:start' "$BATS_TEST_TMPDIR/written")" -eq 1 ]
}

@test "checks summary: an earlier notice becomes one line once every check passes" {
  pull "$old_notice"
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == *"All checks pass. Commit abcdef123456."* ]]
  [[ "$(written)" != *failed* ]]
}

@test "checks summary: keeps the notice while a check is still running and none has failed" {
  pull "$old_notice"
  jobs 2 '{"name":"betterleaks","status":"in_progress","conclusion":null,"html_url":"u"}'
  run bash "$SCRIPTS/checks-summary.sh"
  refute_called "-X PATCH"
}

@test "checks summary: does not write a description that already says the same" {
  pull $'Body text.\n\n<!-- checks-notice:start -->\nAll checks pass. Commit abcdef123456.\n<!-- checks-notice:end -->'
  run bash "$SCRIPTS/checks-summary.sh"
  refute_called "-X PATCH"
}

@test "checks summary: leaves a description whose end marker was removed, rather than cut its text" {
  pull $'Body.\n<!-- checks-notice:start -->\nkept'
  failing
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  refute_called "-X PATCH"
  [[ "$output" == *"end marker"* ]]
}

@test "checks summary: a release pull request's description is release-please's" {
  pull "Release." "release-please--branches--main"
  failing
  run bash "$SCRIPTS/checks-summary.sh"
  refute_called "-X PATCH"
}

@test "checks summary: leaves out skipped checks, the classifier, push runs and workflows it does not follow" {
  failing
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" != *zizmor* ]]
  [[ "$(written)" != *'Changed paths'* ]]
  refute_called "runs/3/jobs"
  refute_called "runs/4/jobs"
}

@test "checks summary: writes nothing for a commit that is no longer the head" {
  export HEAD_SHA=older
  failing
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  refute_called "actions/runs"
}

@test "checks summary: fails when the runs cannot be read" {
  rm runs.json
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -ne 0 ]
  refute_called "-X PATCH"
}

# gate <state>: the Agent Policy status on the commit, and the tool entry that asks for it.
gate() {
  export TOOLS='{"Agent Policy":{"hint":"the diff needs approval","status":true}}'
  echo "{\"statuses\":[{\"context\":\"Agent Policy\",\"state\":\"$1\",\"target_url\":\"u/runs/9\"},{\"context\":\"other\",\"state\":\"failure\",\"target_url\":\"u/o\"}]}" > "$BATS_TEST_TMPDIR/status.json"
}

@test "checks summary: a failing commit status that a tool entry asks for is listed, and other statuses are not" {
  gate failure
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  [[ "$(written)" == *"## Checks: 1 failed"*"- ❌ [Agent Policy](u/runs/9): the diff needs approval"* ]]
  [[ "$(written)" != *"u/o"* ]]
}

@test "checks summary: a passing commit status only counts" {
  pull "$old_notice"
  gate success
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(written)" == *"All checks pass."* ]]
}

@test "checks summary: a run of the gate names the commit in its title, and the pull request is looked up" {
  gate failure
  unset PR_NUMBER
  HEAD_SHA=0000000 GATE_TITLE="Agent Policy for abcdef1234567890" run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  [[ "$(written)" == *"- ❌ [Agent Policy](u/runs/9)"* ]]
}

@test "checks summary: a gate run on a fork's pull request writes nothing" {
  gate failure
  unset PR_NUMBER
  stub gh 'case "$*" in */commits/*/pulls*) ;; *) exit 1 ;; esac'
  GATE_TITLE="Agent Policy for abcdef1234567890" run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  refute_called "-X PATCH"
}
