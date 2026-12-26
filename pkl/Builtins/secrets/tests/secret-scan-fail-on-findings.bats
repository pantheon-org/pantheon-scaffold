#!/usr/bin/env bats
# shellcheck disable=SC2016

# The "Fail on findings" step of scan-secrets.yml (#710): only `outcome=leaks` is a finding. An empty outcome (the install step failed, so no
# scan ran) and `error` (the scan did not finish) must not tell the reader to rotate a secret. The run block is read from the rendered workflow.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  command -v yq >/dev/null || skip "yq is not installed"
  yq -r '.jobs.betterleaks.steps[] | select(.name == "Fail on findings") | .run' \
    "$REPO_ROOT/.github/workflows/scan-secrets.yml" > "$WORK/step.sh"
}

@test "fail on findings: leaks asks to rotate or allow-list the secret" {
  OUTCOME=leaks run bash -e "$WORK/step.sh"
  [ "$status" -eq 1 ]
  assert_output_has "A found secret must be rotated and removed, or allow-listed in .github/betterleaks.toml."
}

# did_not_finish <outcome>: the step fails, blames the run and never mentions a secret to rotate.
did_not_finish() {
  OUTCOME="$1" run bash -e "$WORK/step.sh"
  [ "$status" -eq 1 ]
  assert_output_has "betterleaks did not finish"
  assert_output_has "log above"
  [[ "$output" != *[Rr]otate* ]]
}

@test "fail on findings: an empty outcome, after a failed install, is not a finding" {
  did_not_finish ""
}

@test "fail on findings: outcome=error is not a finding" {
  did_not_finish error
}

@test "fail on findings: an outcome nobody documented is not a finding" {
  did_not_finish surprise
}
