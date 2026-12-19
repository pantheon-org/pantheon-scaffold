#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# checks <bucket[@link]>...: one poll of gh pr checks --json bucket,link, as one JSON line.
checks() {
  local out="" a
  for a in "$@"; do
    out+="{\"bucket\":\"${a%%@*}\",\"link\":\"$([[ "$a" == *@* ]] && printf "%s" "${a#*@}")\"},"
  done
  printf "[%s]" "${out%,}"
}

# job <run> <job>: the link gh pr checks gives an Actions job.
job() { printf "https://github.com/owner/name/actions/runs/%s/job/%s" "$1" "$2"; }

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export TAG=v1.2.3 TAG_SHA=abc123 POLL_SECONDS=0 MAX_POLLS=3
  write_file pkl/PklProject 'version = "1.2.3"'
  # What the stand-in gh answers; a test changes these before it runs the script.
  export TAG_OBJECT_TYPE=commit TAG_OBJECT_SHA=abc123 BRANCH_VERSION=1.2.3 EXISTING_PR="" RELEASE=published RERUN=ok RERUN_TOKEN=rerun-token
  CHECKS="$(checks pass)"
  export CHECKS
  stub gh '
case "$*" in
  "api repos/owner/name/git/ref/tags/v1.2.3") printf "{\"object\":{\"type\":\"%s\",\"sha\":\"%s\"}}" "$TAG_OBJECT_TYPE" "$TAG_OBJECT_SHA" ;;
  "api repos/owner/name/git/tags/annotated1 --jq .object.sha") echo abc123 ;;
  "api repos/owner/name/releases/tags/v1.2.3")
    case "$RELEASE" in
      published) echo "{\"draft\":false,\"prerelease\":true}" ;;
      missing) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;
      *) echo "gh: Server Error (HTTP 502)" >&2; exit 1 ;;
    esac ;;
  "pr list --repo owner/name --head chore/start-1.2.4"*) printf "%s" "$EXISTING_PR" ;;
  "api repos/owner/name/git/ref/heads/main --jq .object.sha") echo mainsha ;;
  "api repos/owner/name/contents/pkl/PklProject?ref=chore/start-1.2.4")
    content="$(printf "version = \"%s\"\n" "$BRANCH_VERSION" | base64 | tr -d "\n")"
    printf "{\"sha\":\"blob1\",\"content\":\"%s\"}" "$content" ;;
  "api --method PUT repos/owner/name/contents/pkl/PklProject"*)
    for a in "$@"; do case "$a" in content=*) printf "%s" "${a#content=}" | base64 -d > "$STUB_DIR/put-content" ;; esac; done ;;
  "pr create"*) echo https://github.com/owner/name/pull/7 ;;
  "pr checks https://github.com/owner/name/pull/7 --json bucket,link")
    # One line of CHECKS per poll; the last line answers every poll after it.
    n=$(($(cat "$STUB_DIR/polls" 2> /dev/null || echo 0) + 1)); echo "$n" > "$STUB_DIR/polls"
    line="$(printf "%s\n" "$CHECKS" | sed -n "${n}p")"
    [ -n "$line" ] || line="$(printf "%s\n" "$CHECKS" | tail -n 1)"
    printf "%s" "$line" ;;
  "run rerun"*)
    printf "%s" "$GH_TOKEN" > "$STUB_DIR/rerun-token"
    [ "$RERUN" = ok ] || { echo "HTTP 403: Resource not accessible by integration" >&2; exit 1; } ;;
  *) ;;
esac'
}

@test "release-bump: opens the next-patch pull request, waits for green checks and squash-merges it" {
  run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api --method POST repos/owner/name/git/refs -f ref=refs/heads/chore/start-1.2.4 -f sha=mainsha"
  [ "$(cat "$STUB_DIR/put-content")" = 'version = "1.2.4"' ]
  assert_called "gh pr create --repo owner/name --base main --head chore/start-1.2.4 --title chore(pkl): start 1.2.4"
  assert_called "gh pr merge https://github.com/owner/name/pull/7 --squash --delete-branch"
  refute_called "--method DELETE"
  assert_file_has "$GITHUB_STEP_SUMMARY" "the version in pkl/PklProject is now 1.2.4"
}

@test "release-bump: an annotated tag is followed to the commit it points at" {
  TAG_OBJECT_TYPE=tag TAG_OBJECT_SHA=annotated1 run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_called "gh api repos/owner/name/git/tags/annotated1 --jq .object.sha"
  assert_called "gh pr merge"
}

@test "release-bump: a tag that is not a plain vX.Y.Z does nothing and succeeds" {
  TAG=v1.2.3-rc.1 run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_output_has "is not a plain vX.Y.Z release tag; no version bump."
  [ ! -s "$CALLS_LOG" ]
}

@test "release-bump: refuses when the tag points at a different commit than the release run" {
  TAG_OBJECT_SHA=other run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "points at other, not at abc123"
  refute_called "--method POST"
}

@test "release-bump: a run that published nothing does nothing and succeeds" {
  RELEASE=missing run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No published release for v1.2.3"
  refute_called "--method POST"
}

@test "release-bump: refuses when the release cannot be read" {
  RELEASE=error run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "Could not read the release for v1.2.3"
  refute_called "--method POST"
}

@test "release-bump: refuses when the version file is missing" {
  rm pkl/PklProject
  run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "pkl/PklProject does not exist on main"
}

@test "release-bump: refuses a version file without exactly one version line" {
  printf 'version = "1.2.3"\nversion = "1.2.3"\n' > pkl/PklProject
  run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has 'must hold exactly one line version = "x.y.z"'
  refute_called "--method POST"
}

@test "release-bump: no bump is needed when main is already above the released version" {
  write_file pkl/PklProject 'version = "1.3.0"'
  run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_output_has "is already at 1.3.0, above the released 1.2.3"
  refute_called "--method POST"
}

@test "release-bump: refuses when main is below the released version" {
  write_file pkl/PklProject 'version = "1.0.0"'
  run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "is at 1.0.0, below the released 1.2.3"
}

@test "release-bump: does not open a second pull request when one is already open" {
  EXISTING_PR=9 run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  assert_output_has "A pull request for chore/start-1.2.4 is already open"
  refute_called "--method POST"
}

@test "release-bump: deletes the branch it made when the file no longer holds the released version" {
  BRANCH_VERSION=1.2.0 run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "does not hold 1.2.3 any more"
  assert_called "gh api --method DELETE repos/owner/name/git/refs/heads/chore/start-1.2.4"
  refute_called "gh pr create"
}

@test "release-bump: leaves the pull request open when a check fails, and keeps its branch" {
  CHECKS="$(checks pass fail)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "1 check(s) failed on https://github.com/owner/name/pull/7. It stays open for you."
  refute_called "gh pr merge"
  refute_called "--method DELETE"
}

@test "release-bump: gives up and leaves the pull request open when the checks never finish" {
  CHECKS="$(checks pending)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "did not finish within 30 minutes"
  refute_called "gh pr merge"
}

@test "release-bump: re-runs a cancelled job once, waits out its old result, and merges when the re-run passes" {
  export MAX_POLLS=6
  CHECKS="$(checks "cancel@$(job 11 21)" "pass@$(job 10 20)")
$(checks "cancel@$(job 11 21)" "pass@$(job 10 20)")
$(checks "pending@$(job 11 31)" "pass@$(job 10 20)")
$(checks "pass@$(job 11 31)" "pass@$(job 10 20)")" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 0 ]
  [ "$(grep -c "gh run rerun 11 --failed" "$CALLS_LOG")" -eq 1 ]
  [ "$(cat "$STUB_DIR/rerun-token")" = rerun-token ]
  assert_called "gh pr merge https://github.com/owner/name/pull/7 --squash --delete-branch"
  assert_file_has "$GITHUB_STEP_SUMMARY" "Re-ran the failed and cancelled jobs of run 11 on https://github.com/owner/name/pull/7, once."
}

@test "release-bump: a job cancelled again after its run was re-run leaves the pull request open, with no second re-run" {
  CHECKS="$(checks "cancel@$(job 11 21)" pass)
$(checks "cancel@$(job 11 31)" pass)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "A check of run 11 on https://github.com/owner/name/pull/7 was cancelled again after its re-run. It stays open for you."
  [ "$(grep -c "gh run rerun" "$CALLS_LOG")" -eq 1 ]
  refute_called "gh pr merge"
}

@test "release-bump: waits for pending checks before re-running, so a real failure elsewhere stops it first" {
  CHECKS="$(checks "cancel@$(job 11 21)" pending)
$(checks "cancel@$(job 11 21)" fail)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "1 check(s) failed on https://github.com/owner/name/pull/7. It stays open for you."
  refute_called "gh run rerun"
}

@test "release-bump: a failed check beside cancelled ones is not re-run" {
  CHECKS="$(checks fail "cancel@$(job 11 21)")" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "1 check(s) failed on https://github.com/owner/name/pull/7. It stays open for you."
  refute_called "gh run rerun"
  refute_called "gh pr merge"
}

@test "release-bump: a cancelled check that is not a GitHub Actions job is not re-run" {
  CHECKS="$(checks "cancel@https://ci.example.com/build/5" pass)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "A cancelled check on https://github.com/owner/name/pull/7 is not a GitHub Actions job (https://ci.example.com/build/5), so it is not re-run. It stays open for you."
  refute_called "gh run rerun"
  refute_called "gh pr merge"
}

@test "release-bump: a re-run the API refuses leaves the pull request open with its reason" {
  RERUN=refused CHECKS="$(checks "cancel@$(job 11 21)" pass)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "Could not re-run run 11 on https://github.com/owner/name/pull/7: HTTP 403: Resource not accessible by integration. It stays open for you."
  refute_called "gh pr merge"
}

@test "release-bump: without RERUN_TOKEN a cancelled job is not re-run" {
  RERUN_TOKEN="" CHECKS="$(checks "cancel@$(job 11 21)" pass)" run bash "$SCRIPTS/release-bump.sh"
  [ "$status" -eq 1 ]
  assert_output_has "RERUN_TOKEN is not set, so run 11 on https://github.com/owner/name/pull/7 cannot be re-run. It stays open for you."
  refute_called "gh run rerun"
}
