#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load test_helper
  common_setup
  BOT="pantheon-ai-bot[bot]@users.noreply.github.com"
  git init -q --bare -b main "$BATS_TEST_TMPDIR/remote.git"
  new_repo
  write_file pkl/Pins.pkl 'old'
  commit_all main
  git push -q "$BATS_TEST_TMPDIR/remote.git" main
  export REPO=owner/name REMOTE="$BATS_TEST_TMPDIR/remote.git" SUMMARY="$BATS_TEST_TMPDIR/summary.md"
  echo "Pins moved." > "$SUMMARY"
  # An open pull request exists when OPEN_PR is set.
  stub gh 'case "$1 $2" in "pr list") printf "%s" "$OPEN_PR" ;; esac'
  # The bot identity comes from the script's own -c options, so the test's environment must not override it.
  unset GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
  git config user.name Someone && git config user.email someone@example.com
}

# push_branch <author email>: a commit on the remote's chore/update-pins that main does not have.
push_branch() {
  git switch -q -c chore/update-pins
  echo "$1" > pkl/Pins.pkl
  GIT_AUTHOR_EMAIL="$1" git commit -q -am "earlier update"
  git push -q "$REMOTE" chore/update-pins
  git switch -q main
  git branch -q -D chore/update-pins
}

@test "open-pin-pull-request: commits the change as the bot, pushes the branch and opens the pull request" {
  echo new > pkl/Pins.pkl
  run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -eq 0 ]
  [ "$(git --git-dir="$REMOTE" log -1 --format=%ae chore/update-pins)" = "$BOT" ]
  [ "$(git --git-dir="$REMOTE" log -1 --format=%s chore/update-pins)" = "chore(deps): update pinned actions" ]
  # A pin moves no behaviour a page describes, so the Docs drift check must not ask for one (check-docs-drift.sh).
  git --git-dir="$REMOTE" log -1 --format=%B chore/update-pins | grep -qE '^Docs-Not-Needed: .+'
  assert_called "gh pr create --repo owner/name --head chore/update-pins --title chore(deps): update pinned actions --body-file $SUMMARY"
}

@test "open-pin-pull-request: opens no second pull request when one is already open" {
  echo new > pkl/Pins.pkl
  OPEN_PR=12 run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -eq 0 ]
  git --git-dir="$REMOTE" rev-parse -q --verify chore/update-pins
  refute_called "gh pr create"
}

@test "open-pin-pull-request: says no pin changed and does nothing when the checkout is clean" {
  run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -eq 0 ]
  assert_output_has "No pin changed."
  run git --git-dir="$REMOTE" rev-parse -q --verify chore/update-pins
  [ "$status" -ne 0 ]
  [ ! -s "$CALLS_LOG" ]
}

@test "open-pin-pull-request: replaces last week's branch when every commit on it is the bot's" {
  push_branch "$BOT"
  echo new > pkl/Pins.pkl
  run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -eq 0 ]
  [ "$(git --git-dir="$REMOTE" show chore/update-pins:pkl/Pins.pkl)" = new ]
  [ "$(git --git-dir="$REMOTE" rev-list --count main..chore/update-pins)" -eq 1 ]
}

@test "open-pin-pull-request: leaves a branch alone when it holds a commit by someone else" {
  push_branch someone-else@example.com
  echo new > pkl/Pins.pkl
  run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -eq 0 ]
  assert_output_has "has a commit that is not the bot's"
  [ "$(git --git-dir="$REMOTE" show chore/update-pins:pkl/Pins.pkl)" = someone-else@example.com ]
  refute_called "gh pr create"
}

@test "open-pin-pull-request: fails when the push is refused" {
  echo new > pkl/Pins.pkl
  REMOTE="$BATS_TEST_TMPDIR/nowhere.git" run bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -ne 0 ]
  refute_called "gh pr create"
}

@test "open-pin-pull-request: fails when REPO, SUMMARY or GH_TOKEN is missing" {
  echo new > pkl/Pins.pkl
  run env -u REPO -u REMOTE bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -ne 0 ]
  assert_output_has "REPO is needed"
  run env -u SUMMARY bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -ne 0 ]
  assert_output_has "SUMMARY is needed"
  run env -u GH_TOKEN bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -ne 0 ]
  assert_output_has "GH_TOKEN is needed"
}

@test "open-pin-pull-request: fails before pushing when REPO is missing and REMOTE is set" {
  echo new > pkl/Pins.pkl
  run env -u REPO bash "$SCRIPTS/open-pin-pull-request.sh"
  [ "$status" -ne 0 ]
  assert_output_has "REPO is needed"
  run git --git-dir="$REMOTE" rev-parse -q --verify chore/update-pins
  [ "$status" -ne 0 ]
}
