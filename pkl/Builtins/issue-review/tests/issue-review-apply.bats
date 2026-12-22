#!/usr/bin/env bats
# shellcheck disable=SC2016

# issue-review-apply.sh turns the model's verdict into one marked comment, the Readiness value and, on a fail, the needs-human label.
# It validates the verdict and builds the comment before any write, reads the author's association from the API, and never lets the
# model's text pick what is written. `gh` is a stand-in: it serves $WORK/issue.json, $WORK/repo.json and $WORK/comments.json, logs
# every call, and writes the body of each write to $WORK/<method>-<kind>.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export ISSUE=12 FIELD_ID=51745934 VERDICT="$WORK/verdict.json"
  printf '{"user":{"login":"author"},"state":"open"}\n' > "$WORK/issue.json"
  printf '{"permission":"write"}\n' > "$WORK/perm-author.json"
  printf '{"owner":{"type":"Organization"}}\n' > "$WORK/repo.json"
  printf '[]\n' > "$WORK/comments.json"
  stub gh '
    method=GET; path=""; query=""; input=""; fields=""
    while [ $# -gt 0 ]; do
      case "$1" in
        api|--paginate) ;;
        -X) shift; method="$1" ;;
        --jq) shift; query="$1" ;;
        --input) shift; input="$(cat "$1")" ;;
        -f) shift; fields="$fields $1" ;;
        *) path="$1" ;;
      esac
      shift
    done
    if [ "$method" != GET ]; then
      [ -e "$WORK/writes-fail" ] && { echo "write refused" >&2; exit 1; }
      case "$path" in
        */issue-field-values) printf "%s" "$input" > "$WORK/$method-field" ;;
        */labels/*) [ -e "$WORK/label-gone" ] && { echo "Label does not exist (HTTP 404)" >&2; exit 1; }; printf "%s" "${path##*/}" > "$WORK/$method-label" ;;
        */labels) printf "%s" "$fields" > "$WORK/$method-label" ;;
        */issues/comments/*) printf "%s" "$input" | jq -r .body > "$WORK/$method-comment-edit" ;;
        */comments) printf "%s" "$input" | jq -r .body > "$WORK/$method-comment" ;;
      esac
      exit 0
    fi
    case "$path" in
      */collaborators/*/permission)
        login="${path%/permission}"; login="${login##*/}"
        [ -e "$WORK/permission-refused" ] && { echo "Resource not accessible by integration (HTTP 403)" >&2; exit 1; }
        [ -e "$WORK/perm-$login.json" ] || { echo "Not Found (HTTP 404)" >&2; exit 1; }
        file="$WORK/perm-$login.json" ;;
      */comments) file="$WORK/comments.json" ;;
      */issues/*) file="$WORK/issue.json" ;;
      *) file="$WORK/repo.json" ;;
    esac
    if [ -n "$query" ]; then jq -r "$query" "$file"; else cat "$file"; fi
  '
}

# verdict <verdict> [summary]: a well-formed verdict with one finding.
verdict() {
  jq -n --arg v "$1" --arg s "${2:-The claims hold at the commit read.}" \
    '{verdict: $v, summary: $s, findings: [{check: "Evidence", result: "valid", evidence: "src/a.rs:3 says x", question: ""}]}' > "$VERDICT"
}

apply() { run bash "$REPO_ROOT/pkl/Builtins/issue-review/assets/issue-review-apply.sh"; }

@test "a pass on an issue whose author can write sets Ready and posts one marked comment" {
  verdict pass
  apply
  [ "$status" -eq 0 ]
  assert_output_has '#12: verdict pass, author author has write access, Readiness Ready'
  [ "$(jq -c . "$WORK/POST-field")" = '{"issue_field_values":[{"field_id":51745934,"value":"Ready"}]}' ]
  assert_file_has "$WORK/POST-comment" '<!-- pantheon-scaffold:issue-review -->'
  assert_file_has "$WORK/POST-comment" 'The claims hold at the commit read.'
  assert_file_has "$WORK/POST-comment" 'a person makes the final call'
  [ ! -e "$WORK/POST-label" ]
}

@test "a pass on an issue whose author can only read sets Backlog and says why" {
  printf '{"permission":"read"}\n' > "$WORK/perm-author.json"
  verdict pass
  apply
  [ "$status" -eq 0 ]
  [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Backlog ]
  assert_file_has "$WORK/POST-comment" 'write access to the repository'
  [ ! -e "$WORK/POST-label" ]
}

@test "the author's permission is read from the API, never from the verdict" {
  printf '{"permission":"triage"}\n' > "$WORK/perm-author.json"
  jq -n '{verdict: "pass", summary: "ok", permission: "admin", author_association: "OWNER", findings: []}' > "$VERDICT"
  apply
  [ "$status" -eq 0 ]
  [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Backlog ]
}

@test "a fail sets Backlog and adds needs-human" {
  verdict fail 'The quoted line is gone.'
  apply
  [ "$status" -eq 0 ]
  [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Backlog ]
  assert_file_has "$WORK/POST-label" 'labels[]=needs-human'
  assert_file_has "$WORK/POST-comment" 'The quoted line is gone.'
}

@test "a rerun edits the marked comment instead of posting a second" {
  jq -n '[{id: 5, body: "<!-- pantheon-scaffold:issue-review -->\nold"}, {id: 6, body: "unrelated"}]' > "$WORK/comments.json"
  verdict pass
  apply
  [ "$status" -eq 0 ]
  [ ! -e "$WORK/POST-comment" ]
  assert_file_has "$WORK/PATCH-comment-edit" 'The claims hold'
  assert_called 'repos/owner/name/issues/comments/5'
}

@test "a malformed verdict fails and writes nothing" {
  for bad in 'not json' '{"verdict":"maybe","summary":"x","findings":[]}' '{"verdict":"pass","findings":[]}' \
    '{"verdict":"pass","summary":"x","findings":[{"check":1}]}' '{"verdict":"pass","summary":"x","findings":"none"}'; do
    printf '%s' "$bad" > "$VERDICT"
    : > "$CALLS_LOG"
    apply
    [ "$status" -eq 1 ]
    assert_output_has 'the verdict is not the expected JSON; nothing was written'
    refute_called '-X'
  done
}

@test "a verdict wrapped in prose or a code fence is read" {
  printf 'Here is my review:\n\n```json\n{"verdict":"pass","summary":"Fine.","findings":[]}\n```\nDone.\n' > "$VERDICT"
  apply
  [ "$status" -eq 0 ]
  [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Ready ]
  assert_file_has "$WORK/POST-comment" 'Fine.'
}

@test "a missing verdict file fails and writes nothing" {
  apply
  [ "$status" -eq 1 ]
  assert_output_has 'no verdict'
  refute_called '-X'
}

@test "a verdict that looks like it holds a key is refused before any write" {
  for key in 'sk-abcdefghijklmnopqrstu' 'ghp_abcdefghijklmnopqrstuvwxyz0123456789' 'github_pat_11ABCDEFG' 'AKIAABCDEFGHIJKLMNOP' '-----BEGIN PRIVATE KEY-----'; do
    verdict pass "leaked $key here"
    : > "$CALLS_LOG"
    apply
    [ "$status" -eq 1 ]
    assert_output_has 'looks like it holds a key'
    refute_called '-X'
  done
}

@test "the comment strips mentions, keeps each finding on one table row and is capped" {
  long="$(printf 'x%.0s' $(seq 1 700))"
  jq -n --arg long "$long" '{verdict: "fail", summary: "ping @owner now", findings: [
    {check: "Evidence", result: "gap", evidence: "a | b\nc", question: ("why " + $long)}]}' > "$VERDICT"
  apply
  [ "$status" -eq 0 ]
  run grep -q '@' "$WORK/POST-comment"
  [ "$status" -ne 0 ]
  assert_file_has "$WORK/POST-comment" 'ping owner now'
  assert_file_has "$WORK/POST-comment" '| Evidence | gap | a \| b c |'
  [ "$(awk 'length > 1000' "$WORK/POST-comment" | wc -l)" -eq 0 ]
}

@test "the issue number must be a number" {
  export ISSUE='12; rm -rf /'
  verdict pass
  apply
  [ "$status" -eq 2 ]
  assert_output_has 'ISSUE must be an issue number'
  refute_called 'gh'
}

@test "a field id that is not a number is refused" {
  export FIELD_ID=Readiness
  verdict pass
  apply
  [ "$status" -eq 2 ]
  assert_output_has 'FIELD_ID must be the numeric id of the Readiness field'
}

@test "a repository owned by a user fails with a named message" {
  printf '{"owner":{"type":"User"}}\n' > "$WORK/repo.json"
  verdict pass
  apply
  [ "$status" -eq 1 ]
  assert_output_has 'issue fields exist only in an organisation'
  refute_called '-X'
}

@test "a field write GitHub refuses names the field id and the options it needs" {
  verdict pass
  touch "$WORK/writes-fail"
  apply
  [ "$status" -eq 1 ]
  assert_output_has 'could not set field 51745934 to Ready'
  assert_output_has 'Backlog and Ready'
}

@test "an author who is not a collaborator is treated as unable to write" {
  rm "$WORK/perm-author.json"
  verdict pass
  apply
  [ "$status" -eq 0 ]
  assert_output_has 'author author has none access, Readiness Backlog'
  [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Backlog ]
}

@test "admin and maintain count as write access" {
  for permission in admin maintain; do
    printf '{"permission":"%s"}\n' "$permission" > "$WORK/perm-author.json"
    rm -f "$WORK/POST-field"
    verdict pass
    apply
    [ "$status" -eq 0 ]
    [ "$(jq -r '.issue_field_values[0].value' "$WORK/POST-field")" = Ready ]
  done
}

@test "a permission read the token is refused stops before any write" {
  touch "$WORK/permission-refused"
  verdict pass
  apply
  [ "$status" -eq 1 ]
  assert_output_has 'could not read the permission of author'
  refute_called '-X'
}

@test "a pass after the review's own fail clears the needs-human label it added" {
  jq -n '[{id: 5, body: "<!-- pantheon-scaffold:issue-review -->\n## Issue review\n\nVerdict: **fail**. Readiness: `Backlog`."}]' > "$WORK/comments.json"
  verdict pass
  apply
  [ "$status" -eq 0 ]
  [ "$(cat "$WORK/DELETE-label")" = needs-human ]
  assert_called 'repos/owner/name/issues/12/labels/needs-human'
}

@test "a pass after a pass, or with no earlier review, leaves the labels alone" {
  jq -n '[{id: 5, body: "<!-- pantheon-scaffold:issue-review -->\n## Issue review\n\nVerdict: **pass**. Readiness: `Ready`."}]' > "$WORK/comments.json"
  verdict pass
  apply
  [ "$status" -eq 0 ]
  [ ! -e "$WORK/DELETE-label" ]
  printf '[]\n' > "$WORK/comments.json"
  apply
  [ ! -e "$WORK/DELETE-label" ]
}

@test "a fail after a fail adds the label again and removes nothing" {
  jq -n '[{id: 5, body: "<!-- pantheon-scaffold:issue-review -->\n## Issue review\n\nVerdict: **fail**. Readiness: `Backlog`."}]' > "$WORK/comments.json"
  verdict fail
  apply
  [ "$status" -eq 0 ]
  [ ! -e "$WORK/DELETE-label" ]
  assert_file_has "$WORK/POST-label" 'labels[]=needs-human'
}

@test "a label a person already removed is not an error" {
  jq -n '[{id: 5, body: "<!-- pantheon-scaffold:issue-review -->\nVerdict: **fail**."}]' > "$WORK/comments.json"
  touch "$WORK/label-gone"
  verdict pass
  apply
  [ "$status" -eq 0 ]
}
