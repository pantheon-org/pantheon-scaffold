#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
}

# needs_tools: the lint tests need mikefarah yq v4 and shellcheck, which GitHub-hosted runners have. A machine without them skips these.
needs_tools() {
  yq --version 2>&1 | grep -q mikefarah || skip "needs mikefarah yq v4 on PATH"
  command -v shellcheck >/dev/null || skip "needs shellcheck on PATH"
}

# action <file> <shell> <run lines>: a composite action with one step.
action() {
  local file="$1" shell="$2"
  shift 2
  mkdir -p "$(dirname "$file")"
  {
    printf 'name: t\nruns:\n  using: composite\n  steps:\n    - name: Build\n      shell: %s\n      run: |\n' "$shell"
    printf '        %s\n' "$@"
  } > "$file"
}

@test "check-action-shell: passes a clean run block" {
  needs_tools
  action .github/actions/a/action.yml 'bash -e {0}' 'echo "$HOME"'
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 0 ]
  assert_output_has "1 run block passed shellcheck."
}

@test "check-action-shell: fails a shell error and names the file and the step" {
  needs_tools
  action .github/actions/a/action.yml bash 'if [ -f x ]; then' 'echo yes'
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 1 ]
  assert_output_has '::error file=.github/actions/a/action.yml::shellcheck fails the run block of the step "Build"'
}

@test "check-action-shell: reads an expression as a value, not as shell" {
  needs_tools
  action .github/actions/a/action.yml bash 'echo "${{ format('"'"'{0}'"'"', inputs.name) }}" ${{ github.sha }}'
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 0 ]
}

@test "check-action-shell: leaves a step in another language alone" {
  needs_tools
  action .github/actions/a/action.yml python 'def f(:'
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 0 ]
  assert_output_has "0 run blocks passed shellcheck."
}

@test "check-action-shell: passes a repository with no action" {
  needs_tools
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 0 ]
}

@test "check-action-shell: stops on a yq that is not mikefarah's" {
  stub yq 'echo "yq 3.0.0"'
  run bash "$SCRIPTS/check-action-shell.sh"
  [ "$status" -eq 2 ]
}
