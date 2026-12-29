#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PR_NUMBER=7 SENDER=octocat REPLY_TOKEN=reply RUN_URL=https://example.test/run/1 PERMISSION=write
  export PULL=$'open\x1frelease-please--branches--main\x1fowner/name\x1ffalse\x1f'
  stub gh '
case "$*" in
  "api repos/owner/name/collaborators/"*) printf "%s\n" "$PERMISSION" ;;
  "api repos/owner/name/pulls/7 "*) printf "%s\n" "$PULL" ;;
esac'
}

command_is() { COMMENT_BODY="$1" run bash "$SCRIPTS/release-command.sh"; }
paused_pull() { printf 'open\x1frelease-please--branches--main\x1fowner/name\x1ffalse\x1fautorelease: pending,release-paused'; }

@test "release-command: /pause labels the release pull request and answers" {
  command_is $'/pause\r\nthanks'
  [ "$status" -eq 0 ]
  assert_called "gh api --method POST repos/owner/name/issues/7/labels -f labels[]=release-paused"
  assert_called "Release paused"
}

@test "release-command: /resume removes the label" {
  PULL="$(paused_pull)" command_is "/resume"
  [ "$status" -eq 0 ]
  assert_called "gh api --method DELETE repos/owner/name/issues/7/labels/release-paused"
}

@test "release-command: /release is refused while paused" {
  PULL="$(paused_pull)" command_is "/release"
  [ "$status" -eq 0 ]
  assert_called "Not released: the release is paused"
  refute_called "gh pr merge"
}

@test "release-command: /release is refused for a draft" {
  PULL=$'open\x1frelease-please--branches--main\x1fowner/name\x1ftrue\x1f' command_is "/release"
  [ "$status" -eq 0 ]
  assert_called "Not released: the pull request is a draft."
}

@test "release-command: a person without write access changes nothing" {
  PERMISSION="read" command_is "/pause"
  [ "$status" -eq 0 ]
  assert_output_has "does not have write access"
  refute_called "labels"
  refute_called "comments"
}

@test "release-command: a fork's release branch is not a release pull request" {
  PULL=$'open\x1frelease-please--branches--main\x1ffork/name\x1ffalse\x1f' command_is "/release"
  [ "$status" -eq 0 ]
  assert_output_has "is not an open release pull request"
  refute_called "gh pr merge"
}

@test "release-command: another pull request is left alone" {
  PULL=$'open\x1ffeat/x\x1fowner/name\x1ffalse\x1f' command_is "/pause"
  [ "$status" -eq 0 ]
  refute_called "--method"
}

@test "release-command: text that is not exactly a command does nothing" {
  command_is "/release please"
  [ "$status" -eq 0 ]
  command_is "please /pause"
  [ "$status" -eq 0 ]
  refute_called "gh api"
}
