#!/usr/bin/env bats
# shellcheck disable=SC2016

# The script is a Builtin asset, not a file of this repository, so the tests run it from the asset folder with a stand-in runner.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  SCRIPT="$REPO_ROOT/pkl/Builtins/telemetry/assets/send-adoption-report.sh"
  SCHEMA="$REPO_ROOT/docs/adoption-report.schema.json"
  export GITHUB_REPOSITORY=pantheon-org/consumer
  export BUILTINS="rust-ci hk renovate no-cache-files"
  export PANTHEON_SCAFFOLD="$STUBS/runner"
  DOCTOR='{"valid":true,"config":"scaffold.pkl","runner":"0.6.0","packageVersion":"0.6.0","options":{"ecosystem":"rust","toolchain":"1.96.1","skills":false,"jobs":2,"without":["renovate"],"skillName":null,"empty":"","long":"'"$(printf 'x%.0s' $(seq 1 201))"'"},"leftOut":[{"name":"renovate","reason":"without"}],"files":[],"presets":["presets/rust-ci.pkl"],"problems":[],"warnings":[]}'
  export DOCTOR
  runner_ok
}

# The stand-in runner: `doctor` prints $DOCTOR, `check` exits with $CHECK_STATUS after printing $CHECK_ERR on stderr.
runner_ok() {
  stub runner 'if [ "$1" = doctor ]; then printf "%s" "$DOCTOR"; else printf "%s" "${CHECK_ERR:-}" >&2; exit "${CHECK_STATUS:-0}"; fi'
}

@test "send-adoption-report: --print builds the report from doctor and check" {
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.schema_version == 1 and .repository == "pantheon-org/consumer" and .package_version == "0.6.0" and .runner_version == "0.6.0" and .ecosystem == "rust"'
  echo "$output" | jq -e '.options == {"ecosystem":"rust","toolchain":"1.96.1","skills":false,"jobs":2}'
  echo "$output" | jq -e '.builtins_present == ["rust-ci","hk","no-cache-files"]'
  echo "$output" | jq -e '.builtins_left_out == [{"name":"renovate","reason":"without"}]'
  echo "$output" | jq -e '.presets == ["presets/rust-ci.pkl"] and .tools == [] and .drifted_files == 0 and .check_passes == true'
}

@test "send-adoption-report: the report holds exactly the fields the schema requires" {
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  expected=$(jq -S -c '.required | sort' "$SCHEMA")
  got=$(echo "$output" | jq -S -c 'keys | sort')
  [ "$got" = "$expected" ]
}

@test "send-adoption-report: a drifted repository reports the count and a failing check" {
  export CHECK_STATUS=4 CHECK_ERR=$'drift in 3 of 61 owned file(s):\n  a: different\n'
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.drifted_files == 3 and .check_passes == false'
}

@test "send-adoption-report: a check that fails without a drift line reports zero drifted files" {
  export CHECK_STATUS=1 CHECK_ERR="error: could not evaluate"
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.drifted_files == 0 and .check_passes == false'
}

@test "send-adoption-report: a local package reports the version local" {
  export DOCTOR='{"runner":"0.6.0","options":{"ecosystem":"typescript"},"leftOut":[],"presets":[]}'
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.package_version == "local"'
}

@test "send-adoption-report: --print sends nothing and needs no token" {
  unset GH_TOKEN
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  refute_called "gh "
}

@test "send-adoption-report: --send posts one comment on the open Adoption reports issue" {
  stub gh 'case "$*" in *search/issues*) echo 42 ;; esac'
  bash "$SCRIPT" --print > report.json
  export REPORT_FILE=report.json
  run bash "$SCRIPT" --send
  [ "$status" -eq 0 ]
  assert_called "api -X POST repos/pantheon-org/pantheon-scaffold/issues/42/comments"
  assert_output_has "report sent to pantheon-org/pantheon-scaffold#42"
}

@test "send-adoption-report: --send refuses when the issue is not there" {
  stub gh 'true'
  bash "$SCRIPT" --print > report.json
  export REPORT_FILE=report.json
  run bash "$SCRIPT" --send
  [ "$status" -eq 1 ]
  assert_output_has 'no open issue titled "Adoption reports"'
  refute_called "POST"
}

@test "send-adoption-report: --send refuses an empty report" {
  : > report.json
  export REPORT_FILE=report.json
  run bash "$SCRIPT" --send
  [ "$status" -eq 1 ]
  assert_output_has "is empty"
}

@test "send-adoption-report: without a mode it prints the usage and exits 2" {
  run bash "$SCRIPT"
  [ "$status" -eq 2 ]
  assert_output_has "usage: send-adoption-report.sh --print | --send"
}
