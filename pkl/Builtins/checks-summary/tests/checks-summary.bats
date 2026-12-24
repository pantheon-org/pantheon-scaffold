#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  cd "$BATS_TEST_TMPDIR" || return 1
  export GH_REPO=org/repo PR_NUMBER=5 HEAD_SHA=abc WORKFLOWS="analysis,Secret scan" GITHUB_OUTPUT="$BATS_TEST_TMPDIR/out"
  export TOOLS='{"ctxharness":{"marker":"<!-- ctxharness-report -->","needsLook":"\\*\\*DRIFT\\*\\*"},"Plumber Score":{"marker":"## Plumber","needsLook":"\\n\\| [0-9]+ \\| (0*[1-9][0-9]* \\| [0-9]+ \\| [0-9]+|0 \\| 0*[1-9][0-9]* \\| [0-9]+|0 \\| 0 \\| 0*[1-9][0-9]*) \\|"}}'
  echo '{"head":{"sha":"abc"}}' > pull.json
  echo '{"workflow_runs":[{"id":1,"name":"analysis","run_number":1},{"id":2,"name":"Secret scan","run_number":1},{"id":3,"name":"mine","run_number":1}]}' > runs.json
  echo '{"jobs":[{"name":"ctxharness","status":"completed","conclusion":"success","html_url":"u/ctx"},{"name":"Plumber Score","status":"completed","conclusion":"success","html_url":"u/plumber"},{"name":"Changed paths","status":"completed","conclusion":"success","html_url":"u/c"},{"name":"zizmor","status":"completed","conclusion":"skipped","html_url":"u/z"}]}' > jobs1.json
  echo '{"jobs":[{"name":"betterleaks","status":"completed","conclusion":"failure","html_url":"u/leaks"},{"name":"kingfisher","status":"in_progress","conclusion":null,"html_url":"u/king"}]}' > jobs2.json
  echo '[]' > comments.json
  stub gh 'case "$2" in
    */pulls/*) cat "$BATS_TEST_TMPDIR/pull.json" ;;
    */actions/runs\?*) cat "$BATS_TEST_TMPDIR/runs.json" ;;
    */runs/1/jobs*) cat "$BATS_TEST_TMPDIR/jobs1.json" ;;
    */runs/2/jobs*) cat "$BATS_TEST_TMPDIR/jobs2.json" ;;
    */comments*) cat "$BATS_TEST_TMPDIR/comments.json" ;;
    *) exit 1 ;;
  esac'
}

summary() { cat "$BATS_TEST_TMPDIR/comment.md"; }

@test "checks summary: one line per check, with its verdict and a link" {
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  [[ "$(summary)" == "<!-- checks-summary -->"* ]]
  [[ "$(summary)" == *'- ✅ [ctxharness](u/ctx)'* ]]
  [[ "$(summary)" == *'- ❌ [betterleaks](u/leaks)'* ]]
  [[ "$(summary)" == *'- ⏳ [kingfisher](u/king)'* ]]
  grep -q '^write=true$' "$GITHUB_OUTPUT"
}

@test "checks summary: leaves out skipped checks, the classifier and workflows it does not follow" {
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(summary)" != *zizmor* ]]
  [[ "$(summary)" != *'Changed paths'* ]]
  refute_called "runs/3/jobs"
}

@test "checks summary: a passing check whose own comment reports findings needs a look and links the comment" {
  echo '[{"user":{"login":"github-actions[bot]"},"html_url":"c/ctx","body":"<!-- ctxharness-report -->\n## Agent docs\n\n**DRIFT**: x"},{"user":{"login":"github-actions[bot]"},"html_url":"c/pl","body":"## Plumber\n\n| Critical | High | Medium | Low |\n| --- | --- | --- | --- |\n| 0 | 2 | 0 | 0 |\n"}]' > comments.json
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(summary)" == *'- ⚠️ [ctxharness](c/ctx)'* ]]
  [[ "$(summary)" == *'- ⚠️ [Plumber Score](c/pl)'* ]]
}

@test "checks summary: a comment another person wrote changes nothing" {
  echo '[{"user":{"login":"someone"},"html_url":"c/x","body":"<!-- ctxharness-report -->\n**DRIFT**"}]' > comments.json
  run bash "$SCRIPTS/checks-summary.sh"
  [[ "$(summary)" == *'- ✅ [ctxharness](u/ctx)'* ]]
}

@test "checks summary: writes nothing for a commit that is no longer the head" {
  echo '{"head":{"sha":"newer"}}' > pull.json
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -eq 0 ]
  [ ! -e comment.md ]
  refute_called "actions/runs"
}

@test "checks summary: fails when the runs cannot be read" {
  rm runs.json
  run bash "$SCRIPTS/checks-summary.sh"
  [ "$status" -ne 0 ]
  [ ! -e comment.md ]
}
