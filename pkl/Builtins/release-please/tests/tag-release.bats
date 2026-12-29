#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007
# tag-release.sh is a template that this repository does not render for itself (it has no `binary`), so the test fills in the two parameters.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export GITHUB_SHA=0123456789abcdef0123456789abcdef01234567
  sed -e 's/{{ crate }}/demo/g' -e 's/{{ workflow }}/release-please/g' \
    "$BATS_TEST_DIRNAME/../assets/tag-release.sh.j2" > "$BATS_TEST_TMPDIR/tag-release.sh"
  write_file crates/demo/Cargo.toml $'[package]\nname = "demo"\nversion = "1.2.3"'
  mkdir -p "$STUB_DIR/tags" "$STUB_DIR/labels" "$STUB_DIR/pulls"
  stub_github
}

# A gh over a small repository kept in $STUB_DIR: tags/<tag>, labels/<name>, and pulls/<number>/ with a title file and a labels folder. $REFUSE
# is a part of a call that GitHub refuses.
stub_github() {
  stub gh '
if [ -n "${REFUSE:-}" ] && [[ "$*" == *"$REFUSE"* ]]; then
  echo "gh: Resource not accessible by integration (HTTP 403)" >&2
  exit 1
fi
repo="repos/owner/name"
case "$*" in
  "api $repo/git/ref/tags/"*) [ -e "$STUB_DIR/tags/${2##*/}" ] ;;
  "api $repo/git/refs -f ref=refs/tags/"*) : > "$STUB_DIR/tags/${4##*/}" ;;
  "api graphql -f owner=owner -f name=name "*"states: MERGED, labels: [\"autorelease: pending\"]"*)
    for pull in "$STUB_DIR"/pulls/*; do
      [ -e "$pull/labels/autorelease: pending" ] || continue
      jq -n --arg n "${pull##*/}" --rawfile t "$pull/title" "{number: (\$n | tonumber), title: (\$t | rtrimstr(\"\n\"))}"
    done | jq -s "{data: {repository: {pullRequests: {nodes: .}}}}" | jq -r "${@: -1}" ;;
  "api $repo/labels/autorelease:%20tagged") [ -e "$STUB_DIR/labels/autorelease: tagged" ] ;;
  "api $repo/labels -f name=autorelease: tagged "*) : > "$STUB_DIR/labels/autorelease: tagged" ;;
  "api $repo/issues/"*"/labels -f labels[]=autorelease: tagged")
    n="${2#"$repo/issues/"}"; : > "$STUB_DIR/pulls/${n%%/*}/labels/autorelease: tagged" ;;
  "api --method DELETE $repo/issues/"*"/labels/autorelease:%20pending")
    n="${4#"$repo/issues/"}"; rm "$STUB_DIR/pulls/${n%%/*}/labels/autorelease: pending" ;;
  *) echo "unexpected gh call: $*" >&2; exit 99 ;;
esac'
}

# merged_pull <number> <title> <label>
merged_pull() {
  mkdir -p "$STUB_DIR/pulls/$1/labels"
  printf '%s\n' "$2" > "$STUB_DIR/pulls/$1/title"
  : > "$STUB_DIR/pulls/$1/labels/$3"
}

# assert_labels <number> <label>: the pull request carries that label and no other.
assert_labels() {
  [ "$(ls "$STUB_DIR/pulls/$1/labels")" = "$2" ] || {
    echo "#$1 carries: $(ls "$STUB_DIR/pulls/$1/labels")" >&2
    return 1
  }
}

# /bin/bash is 3.2 on macOS, which the script has to run under.
tag_release() { run /bin/bash "$BATS_TEST_TMPDIR/tag-release.sh"; }

@test "tag-release: tags the crate version and moves its merged release pull request to tagged" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  : > "$STUB_DIR/labels/autorelease: tagged"
  tag_release
  [ "$status" -eq 0 ]
  assert_called "gh api repos/owner/name/git/refs -f ref=refs/tags/v1.2.3 -f sha=$GITHUB_SHA"
  assert_labels 27 "autorelease: tagged"
  refute_called "repos/owner/name/labels -f name="
  assert_file_has "$GITHUB_STEP_SUMMARY" "Tagged v1.2.3 at $GITHUB_SHA."
  assert_file_has "$GITHUB_STEP_SUMMARY" "Labelled release pull request #27 \"autorelease: tagged\"."
}

@test "tag-release: moves a pull request left pending when the tag already exists" {
  : > "$STUB_DIR/tags/v1.2.3"
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  tag_release
  [ "$status" -eq 0 ]
  refute_called "gh api repos/owner/name/git/refs "
  assert_labels 27 "autorelease: tagged"
}

@test "tag-release: creates the tagged label when the repository does not have it" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  tag_release
  [ "$status" -eq 0 ]
  assert_called "gh api repos/owner/name/labels -f name=autorelease: tagged"
  assert_labels 27 "autorelease: tagged"
}

@test "tag-release: leaves a pending pull request of another version alone" {
  merged_pull 20 "chore(main): release 1.2.2" "autorelease: pending"
  merged_pull 21 "chore(main): release 11.2.3" "autorelease: pending"
  merged_pull 22 "chore(main): release 1.2.30" "autorelease: pending"
  tag_release
  [ "$status" -eq 0 ]
  assert_labels 20 "autorelease: pending"
  assert_labels 21 "autorelease: pending"
  assert_labels 22 "autorelease: pending"
}

@test "tag-release: a second run changes nothing and exits 0" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  tag_release
  [ "$status" -eq 0 ]
  : > "$CALLS_LOG"
  : > "$GITHUB_STEP_SUMMARY"
  tag_release
  [ "$status" -eq 0 ]
  assert_labels 27 "autorelease: tagged"
  refute_called " -f name=autorelease"
  refute_called "/git/refs"
  refute_called "/issues/"
  [ ! -s "$GITHUB_STEP_SUMMARY" ]
}

@test "tag-release: with the published shape release-please has tagged and relabelled, so there is nothing to do" {
  : > "$STUB_DIR/tags/v1.2.3"
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: tagged"
  tag_release
  [ "$status" -eq 0 ]
  assert_output_has "Nothing to relabel."
  refute_called "/git/refs"
  refute_called "/issues/"
}

@test "tag-release: fails and names the pull request when the tagged label cannot be created" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  REFUSE="/labels -f name=" tag_release
  [ "$status" -eq 1 ]
  assert_output_has "::error::Could not move release pull request #27"
  assert_labels 27 "autorelease: pending"
}

@test "tag-release: fails and names the pull request when the tagged label cannot be added" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  REFUSE="-f labels[]=" tag_release
  [ "$status" -eq 1 ]
  assert_output_has "::error::Could not move release pull request #27"
  assert_labels 27 "autorelease: pending"
}

@test "tag-release: fails and names the pull request when the pending label cannot be removed, and the next run finishes" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  REFUSE="--method DELETE" tag_release
  [ "$status" -eq 1 ]
  assert_output_has "::error::Could not move release pull request #27"
  tag_release
  [ "$status" -eq 0 ]
  assert_labels 27 "autorelease: tagged"
}

@test "tag-release: fails when the pull requests cannot be read" {
  REFUSE="graphql" tag_release
  [ "$status" -ne 0 ]
  assert_output_has "HTTP 403"
}

@test "tag-release: moves no label when the tag cannot be created" {
  merged_pull 27 "chore(main): release 1.2.3" "autorelease: pending"
  REFUSE="/git/refs" tag_release
  [ "$status" -ne 0 ]
  assert_labels 27 "autorelease: pending"
}

@test "tag-release: fails when the crate has no version" {
  write_file crates/demo/Cargo.toml '[package]'
  tag_release
  [ "$status" -eq 1 ]
  assert_output_has "::error::Could not read the crate version from crates/demo/Cargo.toml."
  refute_called "gh "
}
