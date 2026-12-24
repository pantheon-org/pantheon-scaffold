#!/usr/bin/env bash
#
# checks-summary.sh
#
# Builds comment.md, one line per check of a pull request: ✅ passed, ⚠️ needs a look, ❌ failed or ⏳ still running, each linking to the
# tool's own comment or to its job. Run by the checks-summary workflow each time one of the workflows it follows has finished. The verdict
# comes from the job; a job that passed needs a look when the tool's own comment reports findings. Only names, verdicts and links are
# written, never the output of a tool.
#
# Env:   GH_TOKEN   a token with actions: read and pull-requests: read
#        GH_REPO    owner/name
#        PR_NUMBER  the pull request
#        HEAD_SHA   the commit the finished run checked
#        WORKFLOWS  the names of the workflows to list, separated by commas
#        TOOLS      JSON by job name: the `marker` that starts the tool's own comment, and `needsLook`, a pattern in it that means findings
# Writes: comment.md, and `write=true` to $GITHUB_OUTPUT when there is a comment to post

set -euo pipefail

: "${GH_REPO:?}" "${PR_NUMBER:?}" "${HEAD_SHA:?}" "${WORKFLOWS:?}"
TOOLS="${TOOLS:-"{}"}"

head_sha="$(gh api "repos/$GH_REPO/pulls/$PR_NUMBER" | jq -r '.head.sha')"
if [ "$head_sha" != "$HEAD_SHA" ]; then
  echo "A newer commit was pushed; its own runs write the summary."
  exit 0
fi

# The newest run of each followed workflow on this commit.
runs="$(gh api "repos/$GH_REPO/actions/runs?head_sha=$HEAD_SHA&event=pull_request&per_page=100" \
  | jq -r --arg names "$WORKFLOWS" '($names | split(",")) as $follow
      | [.workflow_runs[] | select(.name as $n | $follow | index($n))]
      | group_by(.name) | map(max_by(.run_number).id) | .[]')"
comments="$(gh api "repos/$GH_REPO/issues/$PR_NUMBER/comments?per_page=100")"

jobs=""
for run in $runs; do
  found="$(gh api "repos/$GH_REPO/actions/runs/$run/jobs?per_page=100" | jq -c '.jobs[]')"
  jobs="${jobs}${found}"$'\n'
done

lines="$(jq -r -s --argjson comments "$comments" --argjson tools "$TOOLS" '
  def findings($needs):
      $needs != null and (.body | test($needs));
  [ .[]
    | select(.name != "Changed paths" and (.name | startswith("Cancel the run") | not) and .conclusion != "skipped")
    | . as $job
    | ($tools[.name] // {}) as $tool
    | $tool.marker as $marker
    | (if $marker == null then null
       else first($comments[] | select(.user.login == "github-actions[bot]" and (.body | startswith($marker)))) // null end) as $comment
    | (if .status != "completed" then "⏳"
       elif .conclusion == "success" then (if $comment != null and ($comment | findings($tool.needsLook)) then "⚠️" else "✅" end)
       elif .conclusion == "failure" or .conclusion == "timed_out" then "❌"
       else "⚠️" end) as $mark
    | { name: (.name | gsub("[\\[\\]<>`@|]"; "")), mark: $mark, url: ($comment.html_url // .html_url) }
  ]
  | sort_by([({ "❌": 0, "⚠️": 1, "⏳": 2, "✅": 3 })[.mark], .name])
  | .[] | "- \(.mark) [\(.name)](\(.url))"
' <<< "$jobs")"

{
  echo "<!-- checks-summary -->"
  echo "## Checks"
  echo
  echo "${lines:-No check has run on this commit.}"
  echo
  echo "✅ passed, ⚠️ needs a look, ❌ failed, ⏳ running. Commit ${HEAD_SHA:0:12}."
} > comment.md
if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "write=true" >> "$GITHUB_OUTPUT"; fi
