#!/usr/bin/env bats
# shellcheck disable=SC2016 # text for a file, a stub or a query, not to be expanded here
# Tests for .github/scripts/verify-upgrade.sh, with `mise` and `gh` as stand-ins and the real `git`.

load test_helper

setup() {
  common_setup
  export VERSION=0.14.0 REPO=owner/name RUNNER_TEMP="$BATS_TEST_TMPDIR/runner"
  mkdir -p "$RUNNER_TEMP"
  releases v0.13.0 v0.12.0 v0.6.1
  # The runner version of a repository is the text of its `runner` file. `init` writes it and `upgrade` moves it.
  stub mise '
    case "$*" in
      "x github:owner/name@"*" init "*) v="${2##*@}"; echo "$v" > runner; exit "${INIT_EXIT:-0}" ;;
      "lock") exit "${LOCK_EXIT:-0}" ;;
      "install --locked") ;;
      "x -- pantheon-scaffold --version") cat runner ;;
      "x -- pantheon-scaffold upgrade "*)
        test -z "$(git status --porcelain)" || { echo "the tree is not committed" >&2; exit 9; }
        git rev-parse --quiet --verify HEAD > /dev/null || exit 9
        [ -n "${STUCK:-}" ] || echo "$5" > runner
        exit "${UPGRADE_EXIT:-0}" ;;
      "x -- pantheon-scaffold check") exit "${CHECK_EXIT:-0}" ;;
      *) echo "unexpected mise call: $*" >&2; exit 98 ;;
    esac'
}

# releases <tag>...: what `gh release list` answers.
releases() {
  printf '%s\n' "$@" > "$STUBS/releases"
  stub gh 'case "$*" in "release list "*) cat "$STUB_DIR/releases" ;; *) exit 99 ;; esac'
}

verify() { run bash "$SCRIPTS/verify-upgrade.sh" "$@"; }

@test "upgrades from the previous stable release and from the oldest version, with the old runner, and checks with the new one" {
  verify
  [ "$status" -eq 0 ]
  assert_called "mise x github:owner/name@0.13.0 pkl@"
  assert_called "init --package-version 0.13.0 --ecosystem rust"
  assert_called "mise x github:owner/name@0.6.1 pkl@"
  assert_called "init --package-version 0.6.1 --ecosystem rust"
  [ "$(grep -c -- "upgrade 0.14.0$" "$CALLS_LOG")" -eq 2 ]
  [ "$(grep -c -- "pantheon-scaffold check$" "$CALLS_LOG")" -eq 2 ]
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
  [ "$(grep -c -- "upgrade 0.14.0$" "$CALLS_LOG")" -eq 1 ]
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
