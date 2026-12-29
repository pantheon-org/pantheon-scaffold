#!/usr/bin/env bats
# shellcheck disable=SC2016

# The script is a Builtin asset, not a file of this repository, so the tests run it from the asset folder with a stand-in runner.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  SCRIPT="$REPO_ROOT/pkl/Builtins/telemetry/assets/send-adoption-report.sh"
  SCHEMA="$REPO_ROOT/docs/adoption-report.schema.json"
  export GITHUB_REPOSITORY=pantheon-org/consumer
  export BUILTINS="rust-ci hk renovate no-cache-files rust-idioms"
  export SCAFFOLD_MANIFEST="$BATS_TEST_TMPDIR/manifest.json"
  cat >"$SCAFFOLD_MANIFEST" <<'JSON'
{"manifestVersion":1,"files":{
  "a.yml":{"class":"owned","hash":"1","builtins":["rust-ci"]},
  "b.sh":{"class":"owned","hash":"2","builtins":["hk","rust-ci"]},
  "c.json5":{"class":"owned","hash":"3","builtins":["renovate"]},
  "d.sh":{"class":"seed","hash":"4","builtins":["no-cache-files"]},
  "mise.lock":{"class":"external","builtins":["mise"]},
  "presets.txt":{"class":"owned","hash":"5"}}}
JSON
  export PANTHEON_SCAFFOLD="$STUBS/runner"
  # shellcheck disable=SC2089 # JSON, whose quotes are meant literally
  DOCTOR='{"valid":true,"config":"scaffold.pkl","runner":"0.6.0","packageVersion":"0.6.0","options":{"ecosystem":"rust","toolchain":"1.96.1","skills":false,"jobs":2,"without":["renovate"],"skillName":null,"empty":"","long":"'"$(printf 'x%.0s' $(seq 1 201))"'"},"leftOut":[{"name":"renovate","reason":"without"}],"files":[],"presets":["presets/rust-ci.pkl"],"problems":[],"warnings":[]}'
  # shellcheck disable=SC2090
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
  echo "$output" | jq -e '.builtins_present == ["rust-ci","hk","no-cache-files","rust-idioms"]'
  echo "$output" | jq -e '.builtins_rendered == ["hk","no-cache-files","rust-ci"]'
  echo "$output" | jq -e '.builtins_left_out == [{"name":"renovate","reason":"without"}]'
  echo "$output" | jq -e '.presets == ["presets/rust-ci.pkl"] and .tools == [] and .drifted_files == 0 and .check_passes == true'
}

@test "send-adoption-report: a manifest that names no Builtin leaves builtins_rendered out" {
  echo '{"manifestVersion":1,"files":{"a.yml":{"class":"owned","hash":"1"}}}' >"$SCAFFOLD_MANIFEST"
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e 'has("builtins_rendered") | not'
  echo "$output" | jq -e '.builtins_present | length > 0'
}

@test "send-adoption-report: without SCAFFOLD_MANIFEST the manifest is read from .scaffold, else from .pkl-gen" {
  local manifest="$SCAFFOLD_MANIFEST"
  unset SCAFFOLD_MANIFEST
  cd "$BATS_TEST_TMPDIR"
  mkdir -p .pkl-gen
  cp "$manifest" .pkl-gen/manifest.json
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.builtins_rendered == ["hk","no-cache-files","rust-ci"]'
  mkdir -p .scaffold
  echo '{"manifestVersion":1,"files":{"a.yml":{"class":"owned","hash":"1","builtins":["rust-ci"]}}}' >.scaffold/manifest.json
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.builtins_rendered == ["rust-ci"]'
}

@test "send-adoption-report: without SCAFFOLD_PKL the runner is given no config, so it finds it" {
  stub runner 'if [ "$1" = doctor ]; then [ "$2" = --json ] || exit 9; printf "%s" "$DOCTOR"; else [ "$#" -eq 1 ] || exit 9; fi'
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e '.check_passes == true'
}

@test "send-adoption-report: a missing manifest leaves builtins_rendered out" {
  export SCAFFOLD_MANIFEST="$BATS_TEST_TMPDIR/none.json"
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  echo "$output" | jq -e 'has("builtins_rendered") | not'
}

@test "send-adoption-report: the report holds exactly the fields the schema describes" {
  run bash "$SCRIPT" --print
  [ "$status" -eq 0 ]
  expected=$(jq -S -c '.properties | keys | sort' "$SCHEMA")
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

send_env() {
  export REPORT_FILE=report.json ADOPTION_ENDPOINT=https://verifier.example ADOPTION_AUDIENCE=aud
  export ACTIONS_ID_TOKEN_REQUEST_URL="https://token.example/?x=1" ACTIONS_ID_TOKEN_REQUEST_TOKEN=req
}

@test "send-adoption-report: --send asks for a token for the audience and posts the report to the verifier with it" {
  stub curl 'case "$*" in *audience=*) echo "{\"value\":\"jwt-1\"}" ;; *) echo ok ;; esac'
  bash "$SCRIPT" --print > report.json
  send_env
  run bash "$SCRIPT" --send
  [ "$status" -eq 0 ]
  assert_called "audience=aud"
  assert_called "Authorization: Bearer jwt-1"
  assert_called "-X POST https://verifier.example"
  assert_called "--data-binary @report.json"
  assert_output_has "report sent to https://verifier.example"
}

@test "send-adoption-report: --send refuses without an OIDC token request, naming the permission" {
  stub curl 'true'
  bash "$SCRIPT" --print > report.json
  send_env
  unset ACTIONS_ID_TOKEN_REQUEST_URL
  run bash "$SCRIPT" --send
  [ "$status" -eq 1 ]
  assert_output_has "id-token: write"
  refute_called "POST"
}

@test "send-adoption-report: --send refuses when GitHub returns no token" {
  stub curl 'echo "{}"'
  bash "$SCRIPT" --print > report.json
  send_env
  run bash "$SCRIPT" --send
  [ "$status" -eq 1 ]
  assert_output_has "no OIDC token"
  refute_called "POST"
}

@test "send-adoption-report: --send refuses an empty report" {
  : > report.json
  send_env
  run bash "$SCRIPT" --send
  [ "$status" -eq 1 ]
  assert_output_has "is empty"
}

@test "send-adoption-report: without a mode it prints the usage and exits 2" {
  run bash "$SCRIPT"
  [ "$status" -eq 2 ]
  assert_output_has "usage: send-adoption-report.sh --print | --send"
}
