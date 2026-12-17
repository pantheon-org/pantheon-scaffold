#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  # RELEASE_PR: the number of the open release pull request, empty when there is none.
  # MAIN_SHA: the latest commit on main. RUN: the fields (status, conclusion, url, id, head_sha) joined by the unit separator,
  # empty when ci has no run on main.
  export RELEASE_PR=7 MAIN_SHA=abc123 RUN='completed\x1fsuccess\x1fhttps://example.test/run/9\x1f9\x1fabc123'
  stub gh '
case "$*" in
  "pr list"*) printf "%s" "$RELEASE_PR" ;;
  "api repos/owner/name/commits/main --jq .sha") printf "%s\n" "$MAIN_SHA" ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=1 --jq "*)
    [ -z "$RUN" ] || printf "%b\n" "$RUN" ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

@test "check-main-ci-green: passes when the latest main commit's ci run succeeded" {
  run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Main ci is green for commit abc123 (run 9)."
  assert_called "gh pr list --repo owner/name --state open --json number,headRefName"
  assert_called "gh api repos/owner/name/commits/main --jq .sha"
  assert_called "gh api repos/owner/name/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=1 --jq "
}

@test "check-main-ci-green: does nothing when there is no open release pull request" {
  RELEASE_PR="" run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No open release PR; nothing to gate on main ci."
  refute_called "commits/main"
  refute_called "actions/workflows/ci.yml/runs"
}

@test "check-main-ci-green: fails without merging when the latest main ci run failed" {
  RUN='completed\x1ffailure\x1fhttps://example.test/run/9\x1f9\x1fabc123' run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Latest ci run on main commit abc123 is failure (https://example.test/run/9); not merging release PR #7 until main is green."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: main ci is failure ([run](https://example.test/run/9)); not merged."
}

@test "check-main-ci-green: fails when the latest main ci run is still in progress" {
  RUN='in_progress\x1f\x1fhttps://example.test/run/9\x1f9\x1fabc123' run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Latest ci run on main commit abc123 is in_progress (https://example.test/run/9); not merging release PR #7 until main is green."
}

@test "check-main-ci-green: fails when latest main commit has no ci run" {
  RUN="" run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::No ci run found for main commit abc123; not merging release PR #7."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: no ci run found on main (abc123); not merged."
}

@test "check-main-ci-green: fails when the latest ci run is green for an older main commit" {
  RUN='completed\x1fsuccess\x1fhttps://example.test/run/9\x1f9\x1fdef456' run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::No ci run found for main commit abc123 (the latest is for def456); not merging release PR #7."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: no ci run found on main (abc123); not merged."
}

@test "check-main-ci-green: fails when GH_REPO is not set" {
  unset GH_REPO
  run bash "$SCRIPTS/check-main-ci-green.sh"
  [ "$status" -ne 0 ]
}
