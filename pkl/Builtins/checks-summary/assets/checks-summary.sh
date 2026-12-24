#!/usr/bin/env bash
#
# checks-summary.sh
#
# Keeps a notice at the end of a pull request's description, above every comment, that speaks only when a check needs action: one line
# per check that failed (❌) or needs a look (⚠️), and a count of the rest. A green pull request gets nothing; a notice written earlier
# becomes one line once every check passes. A job needs a look when it passed and ran its "Needs a look" step, or ended neither passed
# nor failed. Only names, verdicts, links and the fixed hints are written, never the output of a tool. Only the text between the two
# markers is ever changed. A release-please pull request is left alone, as release-please reads its description.
#
# Run by the checks-summary workflow each time one of the workflows it follows has finished.
#
# Env:   GH_TOKEN   a token with actions: read and pull-requests: write
#        GH_REPO    owner/name
#        PR_NUMBER  the pull request
#        HEAD_SHA   the commit the finished run checked
#        WORKFLOWS  the names of the workflows to read, separated by commas
#        TOOLS      JSON by job name: a `hint` for the line, and `report` true where the run page holds the tool's report

set -euo pipefail

: "${GH_REPO:?}" "${PR_NUMBER:?}" "${HEAD_SHA:?}" "${WORKFLOWS:?}"
TOOLS="${TOOLS:-"{}"}"
start='<!-- checks-notice:start -->'
end='<!-- checks-notice:end -->'

pull="$(gh api "repos/$GH_REPO/pulls/$PR_NUMBER")"
if [ "$(jq -r '.head.sha' <<< "$pull")" != "$HEAD_SHA" ]; then
  echo "A newer commit was pushed; its own runs write the notice."
  exit 0
fi
case "$(jq -r '.head.ref' <<< "$pull")" in
release-please--*)
  echo "A release pull request's description is release-please's; no notice."
  exit 0
  ;;
esac

# The newest run of each followed workflow on this commit.
runs="$(gh api "repos/$GH_REPO/actions/runs?head_sha=$HEAD_SHA&per_page=100" \
  | jq -r --arg names "$WORKFLOWS" '($names | split(",")) as $follow
      | [.workflow_runs[] | select((.event == "pull_request" or .event == "pull_request_target") and (.name as $n | $follow | index($n)))]
      | group_by(.name) | map(max_by(.run_number).id) | .[]')"

jobs=""
for run in $runs; do
  found="$(gh api "repos/$GH_REPO/actions/runs/$run/jobs?per_page=100" | jq -c '.jobs[]')"
  jobs="${jobs}${found}"$'\n'
done

# The verdicts: {failed, look, passed, running, lines}.
verdict="$(jq -c -s --argjson tools "$TOOLS" '
  [ .[]
    | select(.name != "Changed paths" and (.name | startswith("Cancel the run") | not) and .conclusion != "skipped")
    | ($tools[.name] // {}) as $tool
    | (if .status != "completed" then "running"
       elif .conclusion == "failure" or .conclusion == "timed_out" then "failed"
       elif .conclusion != "success" or any(.steps[]?; .name == "Needs a look" and .conclusion == "success") then "look"
       else "passed" end) as $state
    | { name: (.name | gsub("[\\[\\]<>`@|#]"; "")), state: $state, hint: $tool.hint,
        url: (if $tool.report then (.html_url | sub("/job/[0-9]+$"; "")) else .html_url end) }
  ]
  | { failed: map(select(.state == "failed")), look: map(select(.state == "look")),
      passed: (map(select(.state == "passed")) | length), running: (map(select(.state == "running")) | length) }
  | . + { lines: ([ (.failed | sort_by(.name)[] | . + { mark: "❌" }), (.look | sort_by(.name)[] | . + { mark: "⚠️" }) ]
      | map("- \(.mark) [\(.name)](\(.url))" + (if .hint then ": \(.hint)" else "" end)) | join("\n")),
      failed: (.failed | length), look: (.look | length) }
' <<< "$jobs")"
read -r failed look passed running < <(jq -r '"\(.failed) \(.look) \(.passed) \(.running)"' <<< "$verdict")

# Read the description again, so an edit made while the jobs were read is kept.
body="$(gh api "repos/$GH_REPO/pulls/$PR_NUMBER" | jq -r '.body // ""' | tr -d '\r')"
had=false
rest="$body"
if grep -qxF -- "$start" <<< "$body"; then
  if ! awk -v s="$start" -v e="$end" '$0 == s { open = 1 } open && $0 == e { found = 1 } END { exit !found }' <<< "$body"; then
    echo "::warning::The description has the start marker of the notice but not the end marker; nothing changed."
    exit 0
  fi
  had=true
  rest="$(awk -v s="$start" -v e="$end" '$0 == s { skip = 1; next } skip && $0 == e { skip = 0; next } !skip' <<< "$body")"
fi

if [ "$((failed + look))" -gt 0 ]; then
  title=""
  [ "$failed" -eq 0 ] || title="$failed failed"
  if [ "$look" -gt 0 ]; then
    verb=needs
    [ "$look" -eq 1 ] || verb=need
    title="${title:+$title, }$look $verb a look"
  fi
  others="$passed others passed. "
  [ "$passed" -ne 1 ] || others="1 other passed. "
  text="## Checks: $title"$'\n\n'"$(jq -r '.lines' <<< "$verdict")"$'\n\n'"${others}Commit ${HEAD_SHA:0:12}."
elif [ "$had" = true ] && [ "$running" -eq 0 ]; then
  text="All checks pass. Commit ${HEAD_SHA:0:12}."
else
  echo "Nothing to say: no check needs action."
  exit 0
fi

new="$(mktemp)"
trap 'rm -f "$new"' EXIT
{
  if [ -n "$rest" ]; then printf '%s\n\n' "$rest"; fi
  printf '%s\n%s\n%s' "$start" "$text" "$end"
} > "$new"
if [ "$(cat "$new")" = "$body" ]; then
  echo "The notice is already up to date."
  exit 0
fi
gh api -X PATCH "repos/$GH_REPO/pulls/$PR_NUMBER" -F "body=@$new" > /dev/null
