#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031

# A bare `origin` holds the pull request's head under refs/pull/7/head, and the job's clone holds only the base, as on a runner. The
# stubbed `gh` answers from files that hold what GitHub would record: the pulls, the trigger's runs, labels, events and statuses.
setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo "$WORK/author"
  write_file .scaffold/agent-policy.conf $'label ok-label\npath .github/*'
  commit_all base
  export BASE_SHA
  BASE_SHA=$(git rev-parse HEAD)
  git clone -q --bare . "$WORK/origin.git"
  git clone -q "$WORK/origin.git" "$WORK/job"
  export REPO=owner/name HEAD_BRANCH=feature HEAD_OWNER=owner RUN_URL=https://example.test/run
  export PR_AUTHOR_TYPE=User BASE_REF=main
  export DATA="$BATS_TEST_TMPDIR/data"
  mkdir -p "$DATA/statuses"
  : >"$DATA/labels"
  : >"$DATA/authors"
  : >"$DATA/runs"
  : >"$DATA/events"
  : >"$DATA/clock"
  stub gh '
    case "$*" in
      *"-X DELETE"*) : >"$DATA/labels" ;;
      *"/statuses/"*" -f state="*)
        sha=${2##*/}
        state=${4#state=} desc=${8#description=}
        printf "%s\t%s\n" "$desc" "$(now)" >>"$DATA/statuses/$sha"
        printf "%s\t%s\n" "$state" "$desc" >>"$DATA/posted" ;;
      *"/commits/"*"/statuses"*)
        sha=${2%/statuses*} sha=${sha##*/}
        number=${4#*Approved #} number=${number%% *}
        grep "^Approved #$number " "$DATA/statuses/$sha" 2>/dev/null | tail -n 1 |
          awk -F"\t" "{ split(\$1, w, \" \"); print w[3] \"\t\" \$2 }" ;;
      *"/pulls -f"*) printf "7\t%s\t%s\t%s\n" "$PR_AUTHOR_TYPE" "$BASE_REF" "$BASE_SHA" ;;
      *"/runs -f"*) cat "$DATA/runs" ;;
      *"/labels"*) cat "$DATA/labels" ;;
      *"/events"*) cat "$DATA/events" ;;
      *"/pulls/7/commits"*) cat "$DATA/authors" ;;
      *) exit 99 ;;
    esac'
  # Each call is one second later, as GitHub records times.
  cat >"$STUBS/now" <<'SH'
#!/usr/bin/env bash
echo >>"$DATA/clock"
printf '2026-01-01T00:%02d:%02dZ\n' $(($(wc -l <"$DATA/clock") / 60)) $(($(wc -l <"$DATA/clock") % 60))
SH
  chmod +x "$STUBS/now"
}

# push <path> <text>: a commit on the pull request's branch, seen by GitHub now.
push() {
  cd "$WORK/author" || return 1
  write_file "$1" "$2"
  commit_all "$1"
  arrive
}
arrive() {
  export HEAD_SHA
  HEAD_SHA=$(git -C "$WORK/author" rev-parse HEAD)
  git -C "$WORK/author" push -q -f "$WORK/origin.git" HEAD:refs/pull/7/head
  { printf '%s\t%s\n' "$HEAD_SHA" "$(now)"; cat "$DATA/runs"; } >"$DATA/runs.new"
  mv "$DATA/runs.new" "$DATA/runs"
}
add_label() {
  echo ok-label >"$DATA/labels"
  printf 'ok-label\t%s\n' "$(now)" >>"$DATA/events"
}
gate() {
  cd "$WORK/job" || return 1
  run bash "$SCRIPTS/agent-policy-gate.sh"
}
assert_posted() { tail -n 1 "$DATA/posted" | grep -qF -- "$1" || { cat "$DATA/posted" >&2; return 1; }; }

@test "agent-policy-gate: a clean diff posts success without a label" {
  push src/a.rs 'fn a() {}'
  gate
  [ "$status" -eq 0 ]
  assert_posted $'success\tNothing flagged'
  assert_called "repos/owner/name/statuses/$HEAD_SHA"
}

@test "agent-policy-gate: a flagged diff posts failure and names the policy's label" {
  push .github/a.yml x
  gate
  [ "$status" -eq 0 ]
  assert_posted $'failure\tFlagged'
  assert_posted 'add the ok-label label'
  assert_file_has "$GITHUB_STEP_SUMMARY" 'add the `ok-label` label'
  assert_file_has "$GITHUB_STEP_SUMMARY" "flag path .github/a.yml"
}

@test "agent-policy-gate: a label added after the push approves it" {
  push .github/a.yml x
  add_label
  gate
  [ "$status" -eq 0 ]
  assert_posted $'success\tApproved #7 '
  refute_called "-X DELETE"
}

@test "agent-policy-gate: a later push that changes the diff removes the label" {
  push .github/a.yml x
  add_label
  gate
  push .github/a.yml y
  gate
  assert_posted 'failure'
  assert_called "-X DELETE repos/owner/name/issues/7/labels/ok-label"
}

@test "agent-policy-gate: a label older than the head is removed even with no record of it" {
  push src/a.rs 'fn a() {}'
  add_label
  push .github/a.yml x
  gate
  assert_posted 'failure'
  assert_called "-X DELETE"
}

@test "agent-policy-gate: a rebase that leaves the changes as they were keeps the label" {
  push .github/a.yml x
  add_label
  gate
  git -C "$WORK/author" commit -q --amend -m reworded
  arrive
  gate
  assert_posted $'success\tApproved #7 '
  refute_called "-X DELETE"
}

@test "agent-policy-gate: a changed base removes the label, and labelling again approves" {
  push .github/a.yml x
  add_label
  gate
  export BASE_REF=release
  gate
  assert_posted 'failure'
  assert_called "-X DELETE"
  add_label
  gate
  assert_posted 'success'
}

@test "agent-policy-gate: an app's pull request with only app commits is exempt" {
  export PR_AUTHOR_TYPE=Bot
  push .github/a.yml x
  echo Bot >"$DATA/authors"
  gate
  [ "$status" -eq 0 ]
  assert_posted $'success\tExempt'
}

@test "agent-policy-gate: a person's commit on an app's pull request is checked" {
  export PR_AUTHOR_TYPE=Bot
  push .github/a.yml x
  printf 'Bot\nUser\n' >"$DATA/authors"
  gate
  assert_posted 'failure'
}

@test "agent-policy-gate: the policy is the default branch's, whatever the pull request says" {
  push .scaffold/agent-policy.conf $'label ok-label\noff path'
  push .github/a.yml x
  gate
  assert_posted 'failure'
}

@test "agent-policy-gate: no policy on the default branch posts an error" {
  push src/a.rs x
  export POLICY=missing.conf
  gate
  [ "$status" -eq 1 ]
  assert_posted $'error\t'
}

@test "agent-policy-gate: a head with no open pull request posts nothing" {
  push src/a.rs x
  export PR_AUTHOR_TYPE=User
  stub gh ':'
  gate
  [ "$status" -eq 0 ]
  refute_called "statuses"
}
