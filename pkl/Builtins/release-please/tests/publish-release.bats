#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export TAG=v1.2.3 DIST_DIR="$WORK/dist"
  mkdir -p "$DIST_DIR"
  : > "$DIST_DIR/asset-a.tar.gz"
  : > "$DIST_DIR/asset-b.tar.gz"
}

# A gh whose release list holds the drafts named in $DRAFT_IDS (one per line), and which can say whether a release exists.
stub_releases() {
  stub gh '
case "$*" in
  "api repos/owner/name/releases --paginate"*) printf "%s" "$DRAFT_IDS" ;;
  "api repos/owner/name/releases/42 --jq .body") echo "changelog body" ;;
  "release view v1.2.3") [ -n "$RELEASE_EXISTS" ] ;;
  *) ;;
esac'
}

@test "publish-release: uploads the assets to the release-please draft and publishes it as a pre-release" {
  stub_releases
  DRAFT_IDS=42 run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -eq 0 ]
  assert_called "gh release upload v1.2.3 $DIST_DIR/asset-a.tar.gz $DIST_DIR/asset-b.tar.gz"
  assert_called "gh api --method PATCH repos/owner/name/releases/42 -F draft=false -F prerelease=true -f name=v1.2.3 (pre-release)"
  assert_called "Pre-release v1.2.3 of owner/name."
  assert_called "changelog body"
  assert_file_has "$GITHUB_STEP_SUMMARY" "Published the release-please draft for v1.2.3"
}

@test "publish-release: RELEASE_NOTES replaces the default text above the changelog" {
  stub_releases
  DRAFT_IDS=42 RELEASE_NOTES="Hand-made notes." run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -eq 0 ]
  assert_called "Hand-made notes."
}

@test "publish-release: creates the pre-release when a tag was pushed by hand and nothing exists" {
  stub_releases
  DRAFT_IDS="" run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -eq 0 ]
  assert_called "gh release create v1.2.3 $DIST_DIR/asset-a.tar.gz $DIST_DIR/asset-b.tar.gz --verify-tag --prerelease --title v1.2.3 (pre-release)"
  refute_called "gh release upload"
}

@test "publish-release: refuses to re-publish a version that already has a published release" {
  stub_releases
  DRAFT_IDS="" RELEASE_EXISTS=1 run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -eq 1 ]
  assert_output_has "A published version is never re-published"
  refute_called "gh release create"
  refute_called "gh release upload"
}

@test "publish-release: refuses when more than one draft exists for the tag" {
  stub_releases
  DRAFT_IDS=$'42\n43' run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -eq 1 ]
  assert_output_has "More than one draft release exists for v1.2.3"
  refute_called "gh release upload"
}

@test "publish-release: fails without TAG" {
  stub_releases
  unset TAG
  run bash "$SCRIPTS/publish-release.sh"
  [ "$status" -ne 0 ]
  refute_called "gh "
}
