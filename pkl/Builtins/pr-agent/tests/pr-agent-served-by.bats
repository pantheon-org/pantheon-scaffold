#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# pr-agent-served-by.sh reads the "Agent run details" block pr-agent writes into its comments and the pull request description, adds a
# Provider line under the model line, prints it to the job summary, and warns when a fallback wrote the answer. `gh` is a stand-in that serves
# $WORK/pr.json and $WORK/comments.json (the answers of the two reads) and writes each PATCH body to $WORK/patch-<kind>.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  export PR_NUMBER=7
  export PR_AGENT_PRIMARY="openai/deepseek-v4.1-flash"
  export PR_AGENT_PROVIDERS="openai/deepseek-v4.1-flash=opencode.ai openai/glm-5.4=opencode.ai gemini/gemini-3.5-flash=gemini"
  printf '{"body": "A description"}\n' > "$WORK/pr.json"
  printf '[]\n' > "$WORK/comments.json"
  stub gh '
    path=""; query=""; method=GET; body=""
    while [ $# -gt 0 ]; do
      case "$1" in
        api|--paginate) ;;
        -q) shift; query="$1" ;;
        -X) shift; method="$1" ;;
        -f) shift; body="${1#body=}" ;;
        *) path="$1" ;;
      esac
      shift
    done
    if [ "$method" = PATCH ]; then
      case "$path" in
        */issues/comments/*) printf "%s" "$body" > "$WORK/patch-comment" ;;
        *) printf "%s" "$body" > "$WORK/patch-description" ;;
      esac
      exit 0
    fi
    case "$path" in
      */issues/comments/*) jq -r ".[0] | $query" "$WORK/comments.json" ;;
      */issues/*/comments*) jq -r "$query" "$WORK/comments.json" ;;
      *) jq -r "$query" "$WORK/pr.json" ;;
    esac
  '
}

# comment <body>: a comment of github-actions[bot] with this body.
comment() {
  jq -n --arg body "$1" '[{id: 11, user: {login: "github-actions[bot]"}, body: $body}]' > "$WORK/comments.json"
}

details() { printf 'The review\n\n<hr>\n<details> <summary><strong>Agent run details</strong></summary>\n\n%s\n- Time cost: 3.1s\n\n</details>\n' "$1"; }

serve() { run bash "$REPO_ROOT/pkl/Builtins/pr-agent/assets/pr-agent-served-by.sh"; }

@test "pr-agent-served-by: the primary model names its provider and says primary, with no warning" {
  comment "$(details '- Model: openai/deepseek-v4.1-flash')"
  serve
  [ "$status" -eq 0 ]
  grep -qF -- '- Provider: opencode.ai (primary)' "$WORK/patch-comment"
  grep -qF -- 'Time cost' "$WORK/patch-comment"
  assert_output_has "was written by openai/deepseek-v4.1-flash, provider opencode.ai (primary)"
  [[ "$output" != *"::warning::"* ]]
  grep -qF -- 'provider opencode.ai (primary)' "$GITHUB_STEP_SUMMARY"
}

@test "pr-agent-served-by: a fallback warns, names the primary that failed and the model that served" {
  comment "$(details '- Model: gemini/gemini-3.5-flash (fallback)')"
  serve
  [ "$status" -eq 0 ]
  grep -qF -- '- Provider: gemini (fallback)' "$WORK/patch-comment"
  assert_output_has "::warning::PR Agent: the primary model openai/deepseek-v4.1-flash did not answer; the fallback gemini/gemini-3.5-flash wrote the comment"
  grep -qF -- 'provider gemini (fallback)' "$GITHUB_STEP_SUMMARY"
}

@test "pr-agent-served-by: a model other than the configured primary counts as a fallback even without the marker" {
  comment "$(details '- Model: openai/glm-5.4')"
  serve
  grep -qF -- '- Provider: opencode.ai (fallback)' "$WORK/patch-comment"
  assert_output_has "::warning::"
}

@test "pr-agent-served-by: a review that merged several models lists each with its provider" {
  comment "$(details '- Models: openai/deepseek-v4.1-flash, gemini/gemini-3.5-flash (includes fallback)')"
  serve
  grep -qF -- '- Provider: openai/deepseek-v4.1-flash via opencode.ai (primary), gemini/gemini-3.5-flash via gemini (fallback)' "$WORK/patch-comment"
  assert_output_has "::warning::"
}

@test "pr-agent-served-by: the description of a pull request is read and patched too" {
  printf '%s\n' "$(jq -n --arg b "$(details '- Model: openai/deepseek-v4.1-flash')" '{body: $b}')" > "$WORK/pr.json"
  serve
  grep -qF -- '- Provider: opencode.ai (primary)' "$WORK/patch-description"
  assert_output_has "the description was written by"
}

@test "pr-agent-served-by: a model that is not in the provider list takes its litellm prefix as provider" {
  comment "$(details '- Model: mistral/mistral-small-2603 (fallback)')"
  serve
  grep -qF -- '- Provider: mistral (fallback)' "$WORK/patch-comment"
}

@test "pr-agent-served-by: a comment that already has a Provider line is left alone" {
  comment "$(details '- Model: openai/deepseek-v4.1-flash
- Provider: opencode.ai (primary)')"
  serve
  [ "$status" -eq 0 ]
  [ ! -e "$WORK/patch-comment" ]
  assert_output_has "no new comment with run details"
}

@test "pr-agent-served-by: no run details means a notice and exit 0" {
  serve
  [ "$status" -eq 0 ]
  assert_output_has "::notice::PR Agent: no new comment with run details"
  [ ! -e "$WORK/patch-comment" ]
}

@test "pr-agent-served-by: a comment from someone else is not read" {
  jq -n --arg body "$(details '- Model: gemini/gemini-3.5-flash (fallback)')" '[{id: 11, user: {login: "someone"}, body: $body}]' > "$WORK/comments.json"
  serve
  [ ! -e "$WORK/patch-comment" ]
  [[ "$output" != *"::warning::"* ]]
}

@test "pr-agent-served-by: a refused edit warns and still reports the model" {
  comment "$(details '- Model: openai/deepseek-v4.1-flash')"
  stub gh 'case "$*" in
      *PATCH*) exit 1 ;;
      *issues/comments/*) jq -r ".[0] | .body" "$WORK/comments.json" ;;
      *comments*) jq -r ".[] | .id" "$WORK/comments.json" ;;
      *) printf "" ;;
    esac'
  serve
  [ "$status" -eq 0 ]
  assert_output_has "could not add the provider line"
}

@test "pr-agent-served-by: a missing PR_NUMBER is an error" {
  unset PR_NUMBER
  serve
  [ "$status" -ne 0 ]
}

# failed_review: the environment of a run whose review step failed, on an event that asks for a review.
failed_review() {
  export PR_AGENT_OUTCOME=failure
  export PR_AGENT_REVIEW_REQUESTED=true
}

NO_REVIEW="::warning::PR Agent: no review was made"

@test "pr-agent-served-by: a failed review step with no comment warns that no review was made, and exits 0" {
  failed_review
  serve
  [ "$status" -eq 0 ]
  assert_output_has "$NO_REVIEW"
  assert_file_has "$GITHUB_STEP_SUMMARY" "No review was made"
  [[ "$output" != *"::notice::"* ]]
}

@test "pr-agent-served-by: a failed review step that only wrote the description still warns that no review was made" {
  failed_review
  jq -n --arg b "$(details '- Model: openai/deepseek-v4.1-flash')" '{body: $b}' > "$WORK/pr.json"
  serve
  [ "$status" -eq 0 ]
  assert_output_has "the description was written by"
  assert_output_has "$NO_REVIEW"
  assert_file_has "$GITHUB_STEP_SUMMARY" "No review was made"
}

@test "pr-agent-served-by: a failed review step does not count the comment of an earlier run as its review" {
  failed_review
  comment "$(details '- Model: openai/deepseek-v4.1-flash
- Provider: opencode.ai (primary)')"
  serve
  [ "$status" -eq 0 ]
  assert_output_has "$NO_REVIEW"
}

@test "pr-agent-served-by: a posted review raises no such warning, whether the step passed or failed after it" {
  export PR_AGENT_REVIEW_REQUESTED=true
  for outcome in success failure; do
    export PR_AGENT_OUTCOME="$outcome"
    comment "$(details '- Model: openai/deepseek-v4.1-flash')"
    serve
    [ "$status" -eq 0 ]
    assert_output_has "the comment was written by"
    [[ "$output" != *"no review was made"* ]] || return 1
    refute_file_has "$GITHUB_STEP_SUMMARY" "No review was made"
  done
}

@test "pr-agent-served-by: a step that passed or was cancelled with no new comment gets the notice, not the warning" {
  export PR_AGENT_REVIEW_REQUESTED=true
  for outcome in success cancelled skipped; do
    export PR_AGENT_OUTCOME="$outcome"
    serve
    [ "$status" -eq 0 ]
    assert_output_has "::notice::PR Agent: no new comment with run details"
    [[ "$output" != *"::warning::"* ]] || return 1
  done
}

@test "pr-agent-served-by: a failed step on a comment that asked for no review does not warn" {
  failed_review
  export PR_AGENT_REVIEW_REQUESTED=false
  serve
  [ "$status" -eq 0 ]
  assert_output_has "::notice::PR Agent: no new comment with run details"
  [[ "$output" != *"::warning::"* ]]
}

@test "pr-agent-served-by: a failed review still warns when GitHub cannot be read" {
  failed_review
  stub gh 'exit 1'
  serve
  assert_output_has "$NO_REVIEW"
  assert_file_has "$GITHUB_STEP_SUMMARY" "No review was made"
}
