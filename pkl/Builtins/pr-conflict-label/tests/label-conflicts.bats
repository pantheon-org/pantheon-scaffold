#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export RETRY_SLEEP=0 RETRIES=3
  # PRS: the numbers the pull request list returns. MERGEABLE_<n>: true, false or null, what pulls/<n> says. LABELS_<n>: the labels already on it. LIST_FAILS: the list fails.
  export PRS="" LIST_FAILS=""
  stub gh '
case "$*" in
  "api repos/owner/name/pulls?state=open&per_page=100 "*) [ -z "$LIST_FAILS" ] || exit 1; for n in $PRS; do echo "$n"; done ;;
  "api repos/owner/name/pulls/"*)
    n="${2##*/}"; var="MERGEABLE_$n"; lab="LABELS_$n"
    echo "${!var:-true}"
    for l in ${!lab:-}; do echo "$l"; done ;;
  "api -X "*" repos/owner/name/issues/"*) ;;
  *) echo "unstubbed gh call: $*" >&2; exit 99 ;;
esac'
}

@test "label-conflicts: says so and stops when no pull request is open" {
  run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No open pull requests to check."
}

@test "label-conflicts: labels a pull request that conflicts" {
  PRS="1" MERGEABLE_1=false run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1: conflicts, labelled conflict"
  assert_called "gh api -X POST repos/owner/name/issues/1/labels -f labels[]=conflict"
}

@test "label-conflicts: leaves a conflicting pull request that already has the label" {
  PRS="1" MERGEABLE_1=false LABELS_1="bug conflict" run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1: conflicts, already labelled"
  refute_called "issues/1/labels"
}

@test "label-conflicts: removes the label from a pull request that merges cleanly" {
  PRS="1 2" MERGEABLE_1=true LABELS_1="conflict" MERGEABLE_2=true run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1: merges cleanly, removed conflict"
  assert_output_has "PR #2: merges cleanly"
  assert_called "gh api -X DELETE repos/owner/name/issues/1/labels/conflict"
  refute_called "issues/2/labels"
}

@test "label-conflicts: leaves the label alone while mergeability is not computed" {
  PRS="1" MERGEABLE_1=null LABELS_1="conflict" run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_output_has "PR #1: mergeability not computed, label left as it is"
  refute_called "issues/1/labels"
}

@test "label-conflicts: asks again as many times as RETRIES says" {
  PRS="1" MERGEABLE_1=null run bash "$SCRIPTS/label-conflicts.sh"
  [ "$(grep -c 'pulls/1 --jq' "$CALLS_LOG")" -eq 3 ]
}

@test "label-conflicts: checks only PR_NUMBER and does not list" {
  PR_NUMBER=7 MERGEABLE_7=false run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -eq 0 ]
  assert_called "issues/7/labels"
  refute_called "per_page=100"
}

@test "label-conflicts: uses CONFLICT_LABEL as the label name" {
  PRS="1" MERGEABLE_1=false CONFLICT_LABEL="needs-rebase" run bash "$SCRIPTS/label-conflicts.sh"
  assert_called "labels[]=needs-rebase"
}

@test "label-conflicts: fails when GH_REPO is not set" {
  run env -u GH_REPO bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -ne 0 ]
}

@test "label-conflicts: fails when the pull requests cannot be listed" {
  PRS=1 LIST_FAILS=1 run bash "$SCRIPTS/label-conflicts.sh"
  [ "$status" -ne 0 ]
  refute_called "/labels"
}
