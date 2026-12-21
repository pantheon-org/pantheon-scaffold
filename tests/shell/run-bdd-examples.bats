#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  RUNNER="$BATS_TEST_TMPDIR/bin/pantheon-scaffold"
  PACKAGE="$BATS_TEST_TMPDIR/pkl"
  mkdir -p "$(dirname "$RUNNER")" "$PACKAGE"
}

# runner <exit>: a stand-in for the runner. A render writes the seeded example into the --root folder, or fails with <exit>.
runner() {
  cat > "$RUNNER" <<EOF
#!/usr/bin/env bash
root=""
while [ "\$#" -gt 0 ]; do
  if [ "\$1" = --root ]; then root="\$2"; fi
  shift
done
if [ "$1" -ne 0 ]; then echo "pkl eval failed" >&2; exit $1; fi
mkdir -p "\$root/features"
printf 'Feature: Example\n  Scenario: Adding two numbers\n    Then the result is 5\n' > "\$root/features/example.feature"
EOF
  chmod +x "$RUNNER"
}

# mise <how>: a stand-in for mise. `check` passes `run test:bdd` only while the example expects 5, like a runner that checks;
# `always` passes it whatever the example says, like a runner that checks nothing. Every other call succeeds.
mise_stub() {
  case "$1" in
    check) stub mise 'if [ "$1" = run ]; then grep -q "is 5" features/example.feature; fi' ;;
    always) stub mise 'exit 0' ;;
  esac
}

@test "run-bdd-examples: passes when each example passes as rendered and fails once broken" {
  runner 0
  mise_stub check
  run bash "$SCRIPTS/run-bdd-examples.sh" "$RUNNER" "$PACKAGE"
  [ "$status" -eq 0 ]
  assert_output_has "typescript: passed as rendered, failed once broken"
  assert_output_has "rust: passed as rendered, failed once broken"
  assert_called "mise install node npm:@cucumber/cucumber"
}

@test "run-bdd-examples: fails when a broken example still passes" {
  runner 0
  mise_stub always
  run bash "$SCRIPTS/run-bdd-examples.sh" "$RUNNER" "$PACKAGE" typescript
  [ "$status" -eq 1 ]
  assert_output_has "typescript: the example passed with a wrong expected result, so the runner checks nothing"
}

@test "run-bdd-examples: fails when the seeded example fails as rendered" {
  runner 0
  stub mise 'if [ "$1" = run ]; then exit 1; fi'
  run bash "$SCRIPTS/run-bdd-examples.sh" "$RUNNER" "$PACKAGE" rust
  [ "$status" -eq 1 ]
  assert_output_has "rust: the seeded example failed as rendered"
}

@test "run-bdd-examples: fails when the render fails" {
  runner 1
  mise_stub check
  run bash "$SCRIPTS/run-bdd-examples.sh" "$RUNNER" "$PACKAGE" typescript
  [ "$status" -eq 1 ]
  assert_output_has "typescript: the render failed"
  refute_called "mise run"
}

@test "run-bdd-examples: refuses to run without a runner and a package" {
  run bash "$SCRIPTS/run-bdd-examples.sh" "$RUNNER"
  [ "$status" -eq 2 ]
  assert_output_has "usage: run-bdd-examples.sh"
}
