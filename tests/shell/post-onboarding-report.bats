#!/usr/bin/env bats
# shellcheck disable=SC2016 # text for a file, a stub or a query, not to be expanded here
# The precondition, the rendering and the posting of the onboarding report (.agents/skills/onboarding-report/scripts).

load test_helper

setup() {
  common_setup
  SKILL="$REPO_ROOT/.agents/skills/onboarding-report"
  CHECK="$SKILL/scripts/check-spike.sh"
  RENDER="$SKILL/scripts/render-report.sh"
  POST="$SKILL/scripts/post-report.sh"
  cp "$SKILL/assets/templates/report.yaml" report.yaml
  TARGET=https://github.com/example-owner/example-repo
  export SPIKE_TYPE=Spike SPIKE_STATE=open SPIKE_BODY="Assess $TARGET please" PRIVATE=false EXISTING=""
  stub gh 'case "$*" in
    "api user --jq .login") echo me ;;
    "api repos/example-owner/example-repo --jq .private") echo "$PRIVATE" ;;
    *issues/1/comments?per_page*) printf "%s" "$EXISTING" ;;
    "api repos/owner/name/issues/1") jq -n --arg t "$SPIKE_TYPE" --arg s "$SPIKE_STATE" --arg b "$SPIKE_BODY" "{type:{name:\$t},state:\$s,body:\$b}" ;;
    *-X*) cat > "$STUB_DIR/sent.json" ;;
    *) echo "unstubbed gh call: $*" >&2; exit 99 ;;
  esac'
}

# edit <jq filter>: changes the report. JSON is YAML, and yq's own edit can misplace the template's comments.
edit() { yq -o=json '.' report.yaml | jq "$1" > edited && mv edited report.yaml; }

@test "an open Spike that names a public repository passes" {
  run "$CHECK" 1 "$TARGET"
  [ "$status" -eq 0 ]
}

@test "a closed Spike is refused" {
  SPIKE_STATE=closed run "$CHECK" 1 "$TARGET"
  [ "$status" -eq 1 ]
  [[ "$output" == *"is not open"* ]]
}

@test "an issue that is not a Spike is refused" {
  SPIKE_TYPE=Task run "$CHECK" 1 "$TARGET"
  [ "$status" -eq 1 ]
  [[ "$output" == *"is not a Spike"* ]]
}

@test "a Spike that does not name the repository is refused" {
  SPIKE_BODY="Assess https://github.com/example-owner/example-repo-two" run "$CHECK" 1 "$TARGET"
  [ "$status" -eq 1 ]
  [[ "$output" == *"does not name"* ]]
}

@test "a private repository is refused" {
  PRIVATE=true run "$CHECK" 1 "$TARGET"
  [ "$status" -eq 1 ]
  [[ "$output" == *"is private"* ]]
}

@test "the rendering carries the marker, the verdict, the commit and every section" {
  run "$RENDER" report.yaml
  [ "$status" -eq 0 ]
  [ "${lines[0]}" = "<!-- onboarding-report -->" ]
  for part in "onboard-after-changes" "0123456789abcdef0123456789abcdef01234567" "## Gaps" "## What could be ported" \
    "## Scaffold changes" "## Settings no file shows" "## End state" "## Draft follow-up issues" "## Not checked"; do
    [[ "$output" == *"$part"* ]] || { echo "missing $part"; return 1; }
  done
}

@test "text from the repository cannot mention anyone" {
  edit '.gaps[0].evidence = "ask @octocat"'
  run "$RENDER" report.yaml
  [ "$status" -eq 0 ]
  [[ "$output" == *octocat* ]]
  [[ "$output" != *"@octocat"* ]]
}

@test "an empty list says so" {
  edit '.gaps = []'
  run "$RENDER" report.yaml
  [[ "$output" == *$'## Gaps\n\nNone found.'* ]]
}

@test "a first run posts one comment" {
  run "$POST" report.yaml
  [ "$status" -eq 0 ]
  assert_called "gh api -X POST repos/owner/name/issues/1/comments"
  jq -e '.body | startswith("<!-- onboarding-report -->")' "$STUBS/sent.json"
}

@test "a second run updates that comment" {
  EXISTING=77 run "$POST" report.yaml
  [ "$status" -eq 0 ]
  assert_called "gh api -X PATCH repos/owner/name/issues/comments/77"
  refute_called "gh api -X POST"
}

@test "an invalid report is not posted" {
  edit '.verdict = "maybe"'
  run "$POST" report.yaml
  [ "$status" -eq 1 ]
  refute_called "gh api -X"
}

@test "a report on a closed Spike is not posted" {
  SPIKE_STATE=closed run "$POST" report.yaml
  [ "$status" -eq 1 ]
  refute_called "gh api -X"
}

@test "a report too long for one comment is not posted" {
  edit ".end_state = (\"x\" * 70000)"
  run "$POST" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *"too long"* ]]
  refute_called "gh api -X"
}
