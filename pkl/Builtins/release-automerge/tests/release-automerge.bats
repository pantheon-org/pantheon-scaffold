#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  # The release PR the stand-in gh lists; empty means there is none. NO_CHECKS: how many `gh pr checks` calls find no check yet.
  # CHECKS_EXIT: the exit of `gh pr checks --watch` (1 a failed check). The waits are 0 seconds so the tests do not sleep.
  export RELEASE_PR="" MERGE_EXIT=0 UPDATE_EXIT=0 NO_CHECKS=0 CHECKS_EXIT=0 CHECKS_WAIT_TRIES=3 CHECKS_INTERVAL=0
  # The files the release PR changes, one per line, as `gh pr view --json files --jq` prints them, and the release-please
  # configuration of the repository (this repository's draft shape) that says which files a release PR may change.
  export PR_FILES=$'.release-please-manifest.json\nCHANGELOG.md\npkl/PklProject\nversion.txt'
  # MAIN_SHA: the latest commit on main. MAIN_RUN: the fields of the latest ci run on main (status, conclusion, url, id, head_sha)
  # joined by the unit separator, empty when ci has no run on main. MAIN_RUN_ERROR: when set, the ci runs call fails with this text.
  export MAIN_SHA=abc123 MAIN_RUN=$'completed\x1fsuccess\x1fhttps://example.test/run/9\x1f9\x1fabc123' MAIN_RUN_ERROR=""
  # WORKFLOWS: the workflow files on the main commit. RUN_OF_<name> (dashes as underscores, no .yml) overrides MAIN_RUN for one of them.
  # HEAD_OID_STALE: how many reads of the head after a rebase still give the old commit. WATCH_EARLY: how many watches find no check yet.
  export WORKFLOWS=ci.yml WORKFLOWS_ERROR="" HEAD_OID_STALE=0 WATCH_EARLY=0
  release_config '{"release-type":"simple","packages":{".":{"extra-files":[{"type":"generic","path":"pkl/PklProject"}]}}}'
  stub gh '
case "$*" in
  "pr list"*) printf "%s" "$RELEASE_PR" ;;
  "pr view"*"--json labels"*) printf "%s\n" "${LABELS_NOW:-}" ;;
  "pr view"*"--json headRefOid"*)
    n="$(cat "$STUB_DIR/oid-calls" 2> /dev/null || echo 0)"
    echo $((n + 1)) > "$STUB_DIR/oid-calls"
    if [ "$n" -le "$HEAD_OID_STALE" ]; then echo old-head; else echo new-head; fi ;;
  "pr view"*) [ -z "$PR_FILES" ] || printf "%s\n" "$PR_FILES" ;;
  "api repos/owner/name/commits/main --jq .sha") printf "%s\n" "$MAIN_SHA" ;;
  "api repos/owner/name/contents/.github/workflows?ref=$MAIN_SHA --jq "*)
    if [ -n "$WORKFLOWS_ERROR" ]; then echo "$WORKFLOWS_ERROR" >&2; exit 1; fi
    printf "%s\n" $WORKFLOWS ;;
  "api repos/owner/name/actions/workflows/"*"/runs?branch=main&event=push&per_page=1 --jq "*)
    if [ -n "$MAIN_RUN_ERROR" ]; then echo "$MAIN_RUN_ERROR" >&2; exit 1; fi
    file="${2#*actions/workflows/}"; file="${file%%.yml/*}"
    name="RUN_OF_${file//-/_}"
    run="${!name-$MAIN_RUN}"
    [ -z "$run" ] || printf "%s\n" "$run" ;;
  "pr checks "*)
    n="$(cat "$STUB_DIR/checks-calls" 2> /dev/null || echo 0)"
    echo $((n + 1)) > "$STUB_DIR/checks-calls"
    if [ "$n" -lt "$NO_CHECKS" ]; then echo "no checks reported on the release branch" >&2; exit 1; fi
    case " $* " in *" --watch "*)
      w="$(cat "$STUB_DIR/watch-calls" 2> /dev/null || echo 0)"
      echo $((w + 1)) > "$STUB_DIR/watch-calls"
      if [ "$w" -lt "$WATCH_EARLY" ]; then echo "no checks reported on the release branch" >&2; exit 1; fi
      exit "$CHECKS_EXIT" ;;
    esac ;;
  "pr update-branch"*) exit "$UPDATE_EXIT" ;;
  "pr merge"*) exit "$MERGE_EXIT" ;;
esac'
}

release_config() { printf '%s\n' "$1" > "$WORK/release-please-config.json"; }

release_pr() { printf '{"number":7,"title":"chore: release","mergeStateStatus":"%s","isDraft":%s,"headRefName":"release-please--branches--main"}' "$1" "${2:-false}"; }

@test "release-automerge: squash-merges a mergeable release pull request" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Found release PR #7 (mergeStateStatus=CLEAN, draft=false)"
  assert_called "gh pr merge 7 --repo owner/name --squash --delete-branch"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: merged."
}

@test "release-automerge: matches the release branch by prefix" {
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called 'startswith("release-please--branches--main")'
}

@test "release-automerge: does nothing when there is no release pull request" {
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No open release PR found."
  refute_called "gh pr merge"
}

@test "release-automerge: skips a draft" {
  RELEASE_PR="$(release_pr CLEAN true)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #7 is a draft; skipping."
  refute_called "gh pr merge"
}

@test "release-automerge: fails without merging when the latest main ci run failed" {
  RELEASE_PR="$(release_pr BEHIND)" MAIN_RUN=$'completed\x1ffailure\x1fhttps://example.test/run/9\x1f9\x1fabc123' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Latest ci.yml run on main commit abc123 is failure (https://example.test/run/9); not merging PR #7 until main is green."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: main ci.yml is failure ([run](https://example.test/run/9)); not merged."
  refute_called "gh pr update-branch"
  refute_called "gh pr merge"
}

@test "release-automerge: fails without merging when the latest main ci run is still in progress" {
  RELEASE_PR="$(release_pr CLEAN)" MAIN_RUN=$'in_progress\x1f\x1fhttps://example.test/run/9\x1f9\x1fabc123' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Latest ci.yml run on main commit abc123 is in_progress (https://example.test/run/9); not merging PR #7 until main is green."
  refute_called "gh pr merge"
}

@test "release-automerge: fails without merging when latest main commit has no ci run" {
  RELEASE_PR="$(release_pr CLEAN)" MAIN_RUN="" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::No ci.yml run found for main commit abc123; not merging PR #7."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: no ci.yml run found on main (abc123); not merged."
  refute_called "gh pr merge"
}

@test "release-automerge: fails without merging when the latest main ci run is for an older commit" {
  RELEASE_PR="$(release_pr CLEAN)" MAIN_RUN=$'completed\x1fsuccess\x1fhttps://example.test/run/9\x1f9\x1fdef456' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::No ci.yml run found for main commit abc123 (the latest is for def456); not merging PR #7."
  refute_called "gh pr merge"
}

@test "release-automerge: fails without merging when the main ci runs cannot be read" {
  RELEASE_PR="$(release_pr CLEAN)" MAIN_RUN_ERROR="HTTP 500: Internal Server Error" \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Could not read ci.yml runs on main: HTTP 500: Internal Server Error"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: could not read ci.yml runs on main; not merged."
  refute_called "gh pr merge"
}

@test "release-automerge: gates a consumer with no ci.yml on its rendered workflow" {
  export EXTRA_CI_WORKFLOWS=ci-rust.yml
  for workflow in ci-testing.yml ci-rust.yml ci-inline-scripts.yml ci-mise.yml ci-bdd.yml; do
    RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS="$workflow" MAIN_RUN=$'completed\x1ffailure\x1fhttps://example.test/run/9\x1f9\x1fabc123' \
      run bash "$SCRIPTS/release-automerge.sh"
    [ "$status" -ne 0 ]
    assert_output_has "::error::Latest $workflow run on main commit abc123 is failure"
    refute_called "gh pr merge"
  done
}

@test "release-automerge: every CI workflow on main has to be green" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS="ci-rust.yml ci-inline-scripts.yml" EXTRA_CI_WORKFLOWS=ci-rust.yml \
    RUN_OF_ci_rust=$'completed\x1ffailure\x1fhttps://example.test/run/10\x1f10\x1fabc123' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "Main ci-inline-scripts.yml is green"
  assert_output_has "::error::Latest ci-rust.yml run on main commit abc123 is failure"
  refute_called "gh pr merge"
}

@test "release-automerge: a workflow that is not on the main commit is not asked about" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS="ci-testing.yml release.yml" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  refute_called "actions/workflows/ci.yml/"
  refute_called "actions/workflows/ci-rust.yml/"
  refute_called "actions/workflows/release.yml/"
}

@test "release-automerge: a run in which no job ran does not gate" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS=ci-mise.yml MAIN_RUN=$'completed\x1fskipped\x1fhttps://example.test/run/9\x1f9\x1fabc123' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_STEP_SUMMARY" "No CI workflow ran a job on main"
  assert_called "gh pr merge 7"
}

@test "release-automerge: says which workflows it looked for when the repository has none of them" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS=release.yml run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_file_has "$GITHUB_STEP_SUMMARY" "No CI workflow ran a job on main (looked for ci.yml, ci-testing.yml, ci-inline-scripts.yml, ci-mise.yml, ci-bdd.yml); skipping the main ci gate for PR #7."
  assert_called "gh pr merge 7"
}

@test "release-automerge: a repository with no workflows folder skips the gate" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS_ERROR="HTTP 404: Not Found" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: fails without merging when the workflows cannot be listed" {
  RELEASE_PR="$(release_pr CLEAN)" WORKFLOWS_ERROR="HTTP 500: Internal Server Error" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Could not list the workflows on main: HTTP 500: Internal Server Error"
  refute_called "gh pr merge"
}

@test "release-automerge: waits for the head to move after a rebase before it reads checks" {
  RELEASE_PR="$(release_pr BEHIND)" HEAD_OID_STALE=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  [ "$(cat "$STUBS/oid-calls")" -eq 4 ]
  [ "$(grep -n "json headRefOid" "$CALLS_LOG" | tail -1 | cut -d: -f1)" -lt "$(grep -n "pr checks" "$CALLS_LOG" | head -1 | cut -d: -f1)" ]
}

@test "release-automerge: fails without merging when the head never moves after a rebase" {
  RELEASE_PR="$(release_pr BEHIND)" HEAD_OID_STALE=99 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 still has its old head after 3 tries"
  refute_called "gh pr merge"
}

@test "release-automerge: a watch that finds no check yet is waited out, not a failed check" {
  RELEASE_PR="$(release_pr BEHIND)" WATCH_EARLY=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  refute_file_has "$GITHUB_STEP_SUMMARY" "a check failed"
  assert_called "gh pr merge 7"
}

@test "release-automerge: gives up when the watch never finds a check" {
  RELEASE_PR="$(release_pr CLEAN)" WATCH_EARLY=99 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has no checks after 3 tries"
  refute_called "gh pr merge"
}

@test "release-automerge: checks main ci before it rebases or merges" {
  RELEASE_PR="$(release_pr BEHIND)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -n "actions/workflows/ci.yml/runs?branch=main" "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n "pr update-branch 7" "$CALLS_LOG" | cut -d: -f1)" ]
}

@test "release-automerge: rebases a branch that is behind, waits for the new checks, and merges" {
  RELEASE_PR="$(release_pr BEHIND)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr update-branch 7 --repo owner/name --rebase"
  assert_called "gh pr checks 7 --repo owner/name --watch --fail-fast --interval 0"
  assert_called "gh pr merge 7 --repo owner/name --squash --delete-branch"
  assert_file_has "$GITHUB_STEP_SUMMARY" "was BEHIND, rebased; waiting for the checks of the new head."
}

@test "release-automerge: waits for the rebased head's checks to be reported before it watches them" {
  RELEASE_PR="$(release_pr BEHIND)" NO_CHECKS=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
  # Two calls find nothing, the third finds the checks, the fourth watches them.
  [ "$(cat "$STUBS/checks-calls")" -eq 4 ]
}

@test "release-automerge: fails without merging when the rebase fails" {
  RELEASE_PR="$(release_pr BEHIND)" UPDATE_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Could not rebase PR #7"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: could not be rebased; not merged."
}

@test "release-automerge: merges a blocked pull request once its checks pass" {
  RELEASE_PR="$(release_pr BLOCKED)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: fails without merging when the pull request has conflicts" {
  RELEASE_PR="$(release_pr DIRTY)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has conflicts"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: has conflicts; not merged."
}

@test "release-automerge: fails when the merge fails" {
  RELEASE_PR="$(release_pr CLEAN)" MERGE_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  refute_file_has "$GITHUB_STEP_SUMMARY" "merged."
}

@test "release-automerge: fails when GH_REPO is not set" {
  unset GH_REPO
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
}

@test "release-automerge: waits for the checks to pass before it merges" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr checks 7 --repo owner/name --watch --fail-fast --interval 0"
  assert_called "gh pr merge 7"
  [ "$(grep -n "pr checks 7 --repo owner/name --watch" "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n "pr merge" "$CALLS_LOG" | cut -d: -f1)" ]
}

@test "release-automerge: waits for checks to be reported, then merges" {
  RELEASE_PR="$(release_pr CLEAN)" NO_CHECKS=2 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
  # Two calls find nothing, the third finds the checks, the fourth watches them.
  [ "$(cat "$STUBS/checks-calls")" -eq 4 ]
}

@test "release-automerge: fails without merging when a check fails" {
  RELEASE_PR="$(release_pr UNSTABLE)" CHECKS_EXIT=1 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has a failing check"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: a check failed; not merged."
}

@test "release-automerge: fails without merging when no check is ever reported" {
  RELEASE_PR="$(release_pr CLEAN)" NO_CHECKS=99 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 has no checks after 3 tries"
  refute_called "gh pr merge"
  [ "$(cat "$STUBS/checks-calls")" -eq 3 ]
}

@test "release-automerge: reads the main ci gate and checks with CHECKS_TOKEN when it is set" {
  stub gh '
case "$*" in
  "pr list"*) printf "%s" "$RELEASE_PR" ;;
  "api repos/owner/name/commits/main --jq .sha") echo "$MAIN_SHA" ;;
  "api repos/owner/name/contents/"*) echo ci.yml ;;
  "api repos/owner/name/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=1 --jq "*)
    echo "main token: $GH_TOKEN" >> "$CALLS_LOG"; printf "%s\n" "$MAIN_RUN" ;;
  "pr checks"*) echo "checks token: $GH_TOKEN" >> "$CALLS_LOG" ;;
  "pr view"*) printf "%s\n" "$PR_FILES" ;;
esac'
  RELEASE_PR="$(release_pr CLEAN)" CHECKS_TOKEN=checks-token run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "main token: checks-token"
  assert_called "checks token: checks-token"
  refute_called "main token: test-token"
  refute_called "checks token: test-token"
}

@test "release-automerge: merges a release pull request that changes only the release files" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr view 7 --repo owner/name --json files"
  assert_called "gh pr merge 7"
}

@test "release-automerge: reads the changed files after the checks pass and before it merges" {
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -n "pr checks 7 --repo owner/name --watch" "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n "pr view 7 .*--json files" "$CALLS_LOG" | cut -d: -f1)" ]
  [ "$(grep -n "pr view 7 .*--json files" "$CALLS_LOG" | cut -d: -f1)" -lt "$(grep -n "pr merge" "$CALLS_LOG" | cut -d: -f1)" ]
}

@test "release-automerge: refuses a release pull request that changes a file outside the release files" {
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES=$'CHANGELOG.md\n.github/workflows/release.yml\nsrc/main.rs' run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 changes .github/workflows/release.yml, which a release pull request may not change"
  assert_output_has "::error::PR #7 changes src/main.rs, which a release pull request may not change"
  refute_called "gh pr merge"
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7: changes files outside the release files; not merged."
}

@test "release-automerge: allows the files of a cargo-dist release, read from the repository's own configuration" {
  release_config '{"packages":{"crates/adr":{"release-type":"rust","changelog-path":"CHANGELOG.md","extra-files":[{"type":"toml","path":"/Cargo.lock","jsonpath":"$.x"}]}}}'
  RELEASE_TYPE_FILES='{"rust":["Cargo.toml","Cargo.lock"]}' RELEASE_PR="$(release_pr CLEAN)" PR_FILES=$'.release-please-manifest.json\nCargo.lock\ncrates/adr/CHANGELOG.md\ncrates/adr/Cargo.toml' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: allows the files of a node release when the workflow passes them" {
  release_config '{"packages":{".":{"release-type":"node"}}}'
  RELEASE_TYPE_FILES='{"node":["package.json","package-lock.json","npm-shrinkwrap.json","samples/package.json","/changelog.json"]}' RELEASE_PR="$(release_pr CLEAN)" \
    PR_FILES=$'.release-please-manifest.json\nCHANGELOG.md\npackage.json\npackage-lock.json' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: allows a node package's samples manifest under the package and changelog.json at the root" {
  release_config '{"packages":{"packages/web":{"release-type":"node"}}}'
  RELEASE_TYPE_FILES='{"node":["package.json","package-lock.json","npm-shrinkwrap.json","samples/package.json","/changelog.json"]}' RELEASE_PR="$(release_pr CLEAN)" \
    PR_FILES=$'.release-please-manifest.json\nchangelog.json\npackages/web/CHANGELOG.md\npackages/web/package.json\npackages/web/samples/package.json' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: refuses a node package's changelog.json outside the repository root" {
  release_config '{"packages":{"packages/web":{"release-type":"node"}}}'
  RELEASE_TYPE_FILES='{"node":["package.json","package-lock.json","npm-shrinkwrap.json","samples/package.json","/changelog.json"]}' RELEASE_PR="$(release_pr CLEAN)" \
    PR_FILES=$'.release-please-manifest.json\npackages/web/CHANGELOG.md\npackages/web/changelog.json\npackages/web/package.json' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 changes packages/web/changelog.json, which a release pull request may not change"
  refute_called "gh pr merge"
}

@test "release-automerge: refuses a node release that also changes a file outside its release files" {
  release_config '{"packages":{".":{"release-type":"node"}}}'
  RELEASE_TYPE_FILES='{"node":["package.json","package-lock.json","npm-shrinkwrap.json","samples/package.json","/changelog.json"]}' RELEASE_PR="$(release_pr CLEAN)" \
    PR_FILES=$'.release-please-manifest.json\nCHANGELOG.md\npackage.json\nsrc/index.ts' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7 changes src/index.ts, which a release pull request may not change"
  refute_called "gh pr merge"
}

@test "release-automerge: resolves a root package's paths and plain-string extra files" {
  release_config '{"release-type":"simple","changelog-path":"docs/CHANGES.md","packages":{".":{"version-file":"VERSION","extra-files":["crates/a/Cargo.toml"]}}}'
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES=$'.release-please-manifest.json\nVERSION\ncrates/a/Cargo.toml\ndocs/CHANGES.md' \
    run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "gh pr merge 7"
}

@test "release-automerge: refuses a release pull request whose file list is empty" {
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES="" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7: GitHub listed no changed files"
  refute_called "gh pr merge"
}

@test "release-automerge: refuses a file list that may be cut off at 100 files" {
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES="$(for _ in $(seq 1 100); do echo "CHANGELOG.md"; done)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::PR #7: GitHub listed 100 changed files"
  refute_called "gh pr merge"
}

@test "release-automerge: refuses to merge without a release-please configuration" {
  rm "$WORK/release-please-config.json"
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "::error::Cannot read release-please-config.json"
  refute_called "gh pr merge"
}

@test "release-automerge: refuses a release type whose files it does not know" {
  release_config '{"packages":{".":{"release-type":"node"}}}'
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES=$'CHANGELOG.md\npackage.json' run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "release-type node"
  refute_called "gh pr merge"
}

@test "release-automerge: refuses a rust release without the files of its release type" {
  release_config '{"packages":{"crates/adr":{"release-type":"rust"}}}'
  RELEASE_PR="$(release_pr CLEAN)" PR_FILES=$'CHANGELOG.md\ncrates/adr/Cargo.toml' run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -ne 0 ]
  assert_output_has "release-type rust is not one this check knows the files of: simple"
  refute_called "gh pr merge"
}

@test "release-automerge: reads the release-please config under .github/" {
  mkdir -p "$WORK/.github"
  printf '%s\n' '{"packages":{".":{"release-type":"simple","extra-files":["docs/version.md"]}}}' \
    > "$WORK/.github/release-please-config.json"
  printf '{".":"1.0.0"}\n' > "$WORK/.github/release-please-manifest.json"
  export PR_FILES=$'.github/release-please-manifest.json\nCHANGELOG.md\ndocs/version.md'
  RELEASE_PR="$(release_pr CLEAN)" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "pr merge 7"
}

@test "release-automerge: does not merge or rebase a paused release pull request" {
  RELEASE_PR='{"number":7,"mergeStateStatus":"BEHIND","isDraft":false,"labels":[{"name":"release-paused"}]}' run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #7 is paused (label release-paused); not merging."
  assert_file_has "$GITHUB_STEP_SUMMARY" "PR #7 is paused"
  refute_called "gh pr update-branch"
  refute_called "gh pr merge"
}

@test "release-automerge: a pause set while the checks ran stops the merge" {
  RELEASE_PR="$(release_pr CLEAN)" LABELS_NOW="release-paused" run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #7 is paused"
  refute_called "gh pr merge"
}

@test "release-automerge: never picks a release branch of a fork" {
  run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "select(.isCrossRepository | not)"
}

@test "release-automerge: RELEASE_PR_NUMBER limits the run to that pull request" {
  RELEASE_PR_NUMBER=7 run bash "$SCRIPTS/release-automerge.sh"
  [ "$status" -eq 0 ]
  assert_called "select(.number == 7)"
}
