#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PR_NUMBER=7 REPLY_TOKEN=reply SENDER=Octocat APP_SLUG="" COMMENT_BODY=/approve COMMENT_AT=2026-12-29T10:00:00Z
  export HEAD=1111111111111111111111111111111111111111
  export PULL="open"$'\x1f'"$HEAD"$'\x1f'"main,tech-debt" ARRIVED=$'2026-12-29T09:00:00Z\n2026-12-29T09:30:00Z'
  write_file .github/CODEOWNERS $'# owners\n* @octocat @someone\n/pkl/ @other\n'
  stub gh '
case "$*" in
  "api repos/owner/name/pulls/7 "*) printf "%s\n" "$PULL" ;;
  "api -X GET repos/owner/name/actions/workflows/pr-agent-policy-trigger.yml/runs "*) [ -z "$ARRIVED" ] || printf "%s\n" "$ARRIVED" ;;
  "api --method POST "*) ;;
  *) echo "unexpected: $*" >&2; exit 99 ;;
esac'
}

approve() { run bash "$SCRIPTS/agent-policy-approve.sh"; }

@test "agent-policy-approve: a code owner's /approve adds the label and answers" {
  approve
  [ "$status" -eq 0 ]
  assert_called "gh api --method POST repos/owner/name/issues/7/labels -f labels[]=agent-policy-approved"
  assert_called "Approved by @Octocat at 1111111"
}

@test "agent-policy-approve: the label comes from the policy file" {
  write_file .scaffold/agent-policy.conf $'label looked-at\n'
  approve
  [ "$status" -eq 0 ]
  assert_called "labels[]=looked-at"
}

@test "agent-policy-approve: a comment posted through a GitHub App is refused" {
  APP_SLUG=claude approve
  [ "$status" -eq 0 ]
  assert_called "Not approved: the comment was posted through the claude app"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: a person who is not a code owner is refused" {
  SENDER=other approve
  [ "$status" -eq 0 ]
  assert_called "Not approved: @other is not a code owner"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: a repository without CODEOWNERS approves nothing" {
  rm .github/CODEOWNERS
  approve
  [ "$status" -eq 0 ]
  assert_called "is not a code owner"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: a head that arrived after the comment is refused" {
  ARRIVED=2026-12-29T10:00:05Z approve
  [ "$status" -eq 0 ]
  assert_called "Not approved: the branch changed after your comment"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: a head with no trigger run is refused" {
  ARRIVED="" approve
  [ "$status" -eq 0 ]
  assert_called "Not approved: cannot tell when"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: an already labelled pull request is left alone" {
  PULL="open"$'\x1f'"$HEAD"$'\x1f'"agent-policy-approved" approve
  [ "$status" -eq 0 ]
  assert_called "already approved"
  refute_called "issues/7/labels"
}

@test "agent-policy-approve: a closed pull request is left alone" {
  PULL="closed"$'\x1f'"$HEAD"$'\x1f' approve
  [ "$status" -eq 0 ]
  refute_called "--method"
}

@test "agent-policy-approve: text that is not exactly the command does nothing" {
  COMMENT_BODY="/approve please" approve
  [ "$status" -eq 0 ]
  COMMENT_BODY="please /approve" approve
  [ "$status" -eq 0 ]
  refute_called "gh api"
}

@test "agent-policy-approve: a failed API call fails the run" {
  stub gh 'exit 1'
  approve
  [ "$status" -ne 0 ]
}
