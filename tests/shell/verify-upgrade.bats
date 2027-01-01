#!/usr/bin/env bats
# shellcheck disable=SC2016 # text for a file, a stub or a query, not to be expanded here
# Tests for .github/scripts/verify-upgrade.sh, with `mise` and `gh` as stand-ins and the real `git`.

load test_helper

setup() {
  common_setup
  export VERSION=0.14.0 REPO=owner/name RUNNER_TEMP="$BATS_TEST_TMPDIR/runner"
  mkdir -p "$RUNNER_TEMP"
  releases v0.13.0 v0.12.0 v0.6.1
  # The runner version of a repository is the text of its `runner` file. `init` writes it and `upgrade` moves it. The
  # customised consumer is the repository with a `.scaffold/presets` folder: the CUSTOM_* variables fail only that one.
  stub mise '
    custom=""; [ -d .scaffold/presets ] && custom=1
    case "$*" in
      "x github:owner/name@"*" init "*)
        v="${2##*@}"; echo "$v" > runner
        mkdir -p .scaffold
        printf "%s\n" "amends \"package://example/v$v#/Config.pkl\"" "" "import \"package://example/v$v#/Builtins.pkl\"" "" \
          "options {" "  ecosystem = \"rust\"" "}" "" "workflows { ...Builtins.standardWorkflows(options) }" > .scaffold/config.pkl
        mkdir -p .github; echo "version: 2" > .github/dependabot.yml
        [ -z "${OTHER_CONFIG:-}" ] || echo "something else" > .scaffold/config.pkl
        exit "${INIT_EXIT:-0}" ;;
      "x github:owner/name@"*" render --force")
        # The real runner refuses to delete dependabot.yml, which Renovate replaces, while git does not track it, and to
        # render with --force over a tree that is not committed.
        git ls-files --error-unmatch .github/dependabot.yml > /dev/null 2>&1 || exit 3
        test -z "$(git status --porcelain --untracked-files=no)" || exit 3
        mkdir -p .github/workflows
        [ -n "${NO_PRESET:-}" ] || echo "    timeout-minutes: 47" > .github/workflows/ci-testing.yml
        exit "${RENDER_EXIT:-0}" ;;
      "lock") exit "${LOCK_EXIT:-0}" ;;
      "install --locked") [ -z "$custom" ] || [ ! -f upgraded ] || exit "${CUSTOM_INSTALL_EXIT:-0}" ;;
      "x -- pantheon-scaffold --version") cat runner ;;
      "x -- pantheon-scaffold upgrade "*)
        test -z "$(git status --porcelain)" || { echo "the tree is not committed" >&2; exit 9; }
        git rev-parse --quiet --verify HEAD > /dev/null || exit 9
        [ -n "${STUCK:-}" ] || echo "$5" > runner
        touch upgraded
        if [ -n "$custom" ]; then
          [ -z "${DROP_PRESET:-}" ] || echo "    timeout-minutes: 15" > .github/workflows/ci-testing.yml
          exit "${CUSTOM_UPGRADE_EXIT:-0}"
        fi
        exit "${UPGRADE_EXIT:-0}" ;;
      "x -- pantheon-scaffold check") [ -z "$custom" ] || exit "${CUSTOM_CHECK_EXIT:-0}"; exit "${CHECK_EXIT:-0}" ;;
      *) echo "unexpected mise call: $*" >&2; exit 98 ;;
    esac'
}

# releases <tag>...: what `gh release list` answers.
releases() {
  printf '%s\n' "$@" > "$STUBS/releases"
  stub gh 'case "$*" in "release list "*) cat "$STUB_DIR/releases" ;; *) exit 99 ;; esac'
}

verify() { run bash "$SCRIPTS/verify-upgrade.sh" "$@"; }

# The folder the script made its repositories in.
consumers() { echo "$RUNNER_TEMP"/verify-upgrade.*; }

@test "upgrades from the previous stable release and from the oldest version, with the old runner, and checks with the new one" {
  verify
  [ "$status" -eq 0 ]
  assert_called "mise x github:owner/name@0.13.0 pkl@"
  assert_called "init --package-version 0.13.0 --ecosystem rust"
  assert_called "mise x github:owner/name@0.6.1 pkl@"
  assert_called "init --package-version 0.6.1 --ecosystem rust"
  [ "$(grep -c -- "upgrade 0.14.0$" "$CALLS_LOG")" -eq 3 ]
  [ "$(grep -c -- "pantheon-scaffold check$" "$CALLS_LOG")" -eq 3 ]
  refute_called "--dry-run"
  assert_output_has "0.13.0 to 0.14.0: upgraded and checked"
  assert_output_has "0.6.1 to 0.14.0: upgraded and checked"
}

@test "an upgrade that does not exit 0 fails, and nothing is checked after it" {
  UPGRADE_EXIT=3 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::0.13.0 to 0.14.0: upgrade failed (exit 3)"
  refute_called "pantheon-scaffold check"
}

@test "a check that does not exit 0 fails" {
  CHECK_EXIT=4 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::0.13.0 to 0.14.0: check failed (exit 4)"
}

@test "an upgrade that leaves the old runner in place fails" {
  STUCK=1 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::0.13.0 to 0.14.0: upgrade failed: the runner is 0.13.0, not 0.14.0"
}

@test "a failure before the upgrade is reported as setup" {
  INIT_EXIT=1 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::0.13.0 to 0.14.0: setup failed (exit 1)"
  refute_called "upgrade 0.14.0"

  LOCK_EXIT=2 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::0.13.0 to 0.14.0: setup failed (exit 2)"
}

@test "commits on a machine that has no git identity" {
  unset GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
  export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=user.useConfigOnly GIT_CONFIG_VALUE_0=true
  verify
  [ "$status" -eq 0 ]
}

@test "the previous release is the highest one below the version, compared as versions" {
  releases v0.15.0 v0.9.0 v0.14.0 v0.10.0 v0.6.1
  verify
  [ "$status" -eq 0 ]
  assert_called "github:owner/name@0.10.0 "
  refute_called "github:owner/name@0.15.0 "
  refute_called "github:owner/name@0.14.0 "
  refute_called "github:owner/name@0.9.0 "
}

@test "asks for stable releases only" {
  verify
  assert_called "gh release list --repo owner/name --exclude-drafts --exclude-pre-releases"
}

@test "runs once when the previous release is the oldest version" {
  releases v0.6.1 v0.5.2
  verify
  [ "$status" -eq 0 ]
  [ "$(grep -c -- "upgrade 0.14.0$" "$CALLS_LOG")" -eq 2 ]
}

@test "fails when there is no earlier stable release" {
  releases v0.15.0
  verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::no stable release below 0.14.0"
  refute_called "mise"
}

@test "starts from the versions it is given, without asking for the releases" {
  verify 0.4.2
  [ "$status" -eq 0 ]
  assert_called "github:owner/name@0.4.2 "
  refute_called "github:owner/name@0.6.1 "
  refute_called "gh release list"
  refute_called "render --force"
}

@test "needs VERSION and REPO" {
  unset VERSION
  verify
  [ "$status" -ne 0 ]
  assert_output_has "VERSION"

  export VERSION=0.14.0
  unset REPO
  verify
  [ "$status" -ne 0 ]
  assert_output_has "REPO"
}

@test "upgrades a customised consumer from the previous release, with a Preset, an option and a Renovate config" {
  verify
  [ "$status" -eq 0 ]
  assert_output_has "customised consumer, 0.13.0 to 0.14.0: upgraded and checked"
  assert_called "mise x github:owner/name@0.13.0 pkl@0.33.0 -- pantheon-scaffold render --force"
  dir="$(consumers)/customised"
  grep -q 'timeout-minutes` = 47' "$dir/.scaffold/presets/ci.pkl"
  grep -qF 'import "package://example/v0.13.0#/Presets.pkl"' "$dir/.scaffold/presets/ci.pkl"
  grep -qF 'import "presets/ci.pkl" as ci' "$dir/.scaffold/config.pkl"
  grep -qF 'presets { "presets/ci.pkl" }' "$dir/.scaffold/config.pkl"
  grep -qF 'workflows = ci.apply(Builtins.standardWorkflows(options))' "$dir/.scaffold/config.pkl"
  grep -qF 'releaseAutomergeCron = "17 3 * * 1"' "$dir/.scaffold/config.pkl"
  [ -f "$dir/.github/renovate.json5" ]
}

@test "a case of a fixed fault joins once the previous release has the fix" {
  releases v0.13.5 v0.6.1
  verify
  [ "$status" -eq 0 ]
  refute_in_config dependencyDashboard
  refute_in_config runnerVersion

  rm -rf "$RUNNER_TEMP"/verify-upgrade.*
  releases v0.13.6 v0.6.1
  verify
  grep -qF 'dependencyDashboard = true' "$(consumers)/customised/.scaffold/config.pkl"
  refute_in_config runnerVersion

  rm -rf "$RUNNER_TEMP"/verify-upgrade.*
  releases v0.13.7 v0.6.1
  verify
  grep -qF 'dependencyDashboard = true' "$(consumers)/customised/.scaffold/config.pkl"
  grep -qF 'runnerVersion = "0.13.7"' "$(consumers)/customised/.scaffold/config.pkl"
}

refute_in_config() { ! grep -qF "$1" "$(consumers)/customised/.scaffold/config.pkl"; }

@test "an upgrade of the customised consumer that does not exit 0 fails and names it" {
  CUSTOM_UPGRADE_EXIT=3 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: upgrade failed (exit 3)"
}

@test "a check of the customised consumer that does not exit 0 fails and names it" {
  CUSTOM_CHECK_EXIT=4 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: check failed (exit 4)"
}

@test "a locked install that does not exit 0 after the upgrade of the customised consumer fails" {
  CUSTOM_INSTALL_EXIT=5 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: install failed (exit 5)"
}

@test "a Preset whose change is gone after the upgrade fails" {
  DROP_PRESET=1 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: preset failed: .github/workflows/ci-testing.yml"
}

@test "a customised consumer that cannot be set up is reported as setup" {
  OTHER_CONFIG=1 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: setup failed"

  RENDER_EXIT=6 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: setup failed (exit 6)"

  NO_PRESET=1 verify
  [ "$status" -eq 1 ]
  assert_output_has "::error::customised consumer, 0.13.0 to 0.14.0: setup failed: the Preset changed nothing"
}
