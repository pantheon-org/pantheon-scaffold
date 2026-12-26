#!/usr/bin/env bash
#
# issue-review-apply.sh
#
# Applies the verdict of an issue review (#684, ADR-0060, #757). The model that wrote the verdict ran in another job with no token;
# this script holds `issues: write` and never lets the model's text choose what is written. It checks the verdict's shape before any
# write, refusing text that looks like a key. On a pass from an author with write access to the repository (admin, maintain or
# write, read from the API, never from the verdict) it moves the issue's native Status from the backlog category, or from no
# Status, to the repository's first status in the planned category (`Todo` by default). It never lowers a Status, never writes one
# on a fail, and a Status it cannot read or set is a warning rather than a failure. Write access is read rather than the author
# association, which a workflow token reports wrongly for an organisation member whose membership is private.
# With FIELD_ID set (deprecated) it also sets the Readiness field: `Ready` on such a pass, `Backlog` otherwise.
# It posts one comment marked <!-- pantheon-scaffold:issue-review -->, or edits it on a rerun, and on a failing verdict it adds
# `needs-human`. A passing rerun removes `needs-human` only when the review's own earlier comment recorded a fail, so a label a
# person added stays. Run by .github/workflows/repo-issue-review.yml.
#
# Env: GH_TOKEN, GH_REPO (owner/name)
#      ISSUE     the issue number
#      FIELD_ID  optional, deprecated: the numeric id of the organisation's Readiness field (options Backlog and Ready)
#      VERDICT   the verdict file: the model's output, whose JSON object (from its first `{` to its last `}`) is
#                {verdict: "pass"|"fail", summary, findings: [{check, result, evidence, question}]}

set -euo pipefail

: "${GH_REPO:?GH_REPO is required (owner/name)}"
issue="${ISSUE:-}"
field="${FIELD_ID:-}"
file="${VERDICT:-verdict.json}"
marker='<!-- pantheon-scaffold:issue-review -->'
human=needs-human
errors="${TMPDIR:-/tmp}"

case "$issue" in '' | *[!0-9]*)
  echo "ISSUE must be an issue number, got '$issue'" >&2
  exit 2
  ;;
esac
case "$field" in *[!0-9]*)
  echo "FIELD_ID must be the numeric id of the Readiness field, got '$field'" >&2
  exit 2
  ;;
esac

if [ ! -s "$file" ]; then
  echo "no verdict in $file; nothing was written" >&2
  exit 1
fi
shape='(.verdict == "pass" or .verdict == "fail") and (.summary | type == "string") and (.findings | type == "array")
  and all(.findings[]; (.check, .result, .evidence, .question) | type == "string")'
json="$(jq -R -s 'capture("(?<j>\\{.*\\})"; "p").j | fromjson' "$file" 2>/dev/null || true)"
if [ -z "$json" ] || ! jq -e "$shape" <<< "$json" >/dev/null 2>&1; then
  echo "the verdict is not the expected JSON; nothing was written" >&2
  exit 1
fi
if grep -Eq 'sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*KEY-----' <<< "$json"; then
  echo "the verdict looks like it holds a key; nothing was written" >&2
  exit 1
fi

# clean <max>: one line, no mention, pipes escaped for a table cell, at most <max> characters.
# shellcheck disable=SC2016 # jq variables, not shell ones
clean='def clean($max): gsub("[\r\n]+"; " ") | gsub("@"; "") | gsub("\\|"; "\\|") | if length > $max then .[:$max] + "…" else . end;'
outcome="$(jq -r '.verdict' <<< "$json")"

if [ -n "$field" ]; then
  owner_type="$(gh api "repos/$GH_REPO" --jq '.owner.type')"
  if [ "$owner_type" != Organization ]; then
    echo "issue fields exist only in an organisation; $GH_REPO is owned by a $owner_type" >&2
    exit 1
  fi
fi
author="$(gh api "repos/$GH_REPO/issues/$issue" --jq '.user.login')"
# A 404 means the author is not a collaborator, which reads as no access; any other failure stops, so a token that cannot read
# permissions is not mistaken for an issue nobody may act on.
if ! permission="$(gh api "repos/$GH_REPO/collaborators/$author/permission" --jq '.permission' 2>"$errors/permission.err")"; then
  if grep -q "HTTP 404" "$errors/permission.err"; then
    permission=none
  else
    echo "could not read the permission of $author on $GH_REPO: $(cat "$errors/permission.err"); nothing was written" >&2
    exit 1
  fi
fi
case "$outcome:$permission" in
  pass:admin | pass:maintain | pass:write) ready=true value=Ready note="" ;;
  pass:*) ready=false value=Backlog note="The review passed, but the bot moves an issue to the planned status only when its author has write access to the repository; a person can move it to the planned status by hand." ;;
  *) ready=false value=Backlog note="A person needs to answer the gaps below; the issue is labelled \`$human\`." ;;
esac

# The native Status: read it, and on a ready verdict move it up out of the backlog category. Never down, never on a fail.
# shellcheck disable=SC2016 # GraphQL variables, not shell ones
status_query='query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) {
  issue(number: $number) { id status { name category { key } } } planningStatuses(first: 50) { nodes { id name category { key } } } } }'
# shellcheck disable=SC2016 # GraphQL variables, not shell ones
status_write='mutation($issue: ID!, $status: ID!) { setIssueStatus(input: {issueId: $issue, statusId: $status}) { issue { number } } }'
shown=unknown report=unknown
if statuses="$(gh api graphql -f query="$status_query" -f owner="${GH_REPO%/*}" -f name="${GH_REPO#*/}" -F number="$issue" 2>"$errors/status.err")"; then
  current="$(jq -r '.data.repository.issue.status.name // "no status"' <<< "$statuses")"
  key="$(jq -r '.data.repository.issue.status.category.key // "none"' <<< "$statuses")"
  shown="$current" report="$current"
  if [ "$ready" = true ] && { [ "$key" = backlog ] || [ "$key" = none ]; }; then
    planned="$(jq -c '[.data.repository.planningStatuses.nodes[]? | select(.category.key == "planned")][0] // empty' <<< "$statuses")"
    if [ -z "$planned" ]; then
      echo "warning: the repository has no status in the planned category, so #$issue stays at $current" >&2
    else
      target="$(jq -r '.name' <<< "$planned")"
      if error="$(gh api graphql -f query="$status_write" -f issue="$(jq -r '.data.repository.issue.id' <<< "$statuses")" \
        -f status="$(jq -r '.id' <<< "$planned")" 2>&1 >/dev/null)"; then
        shown="$target" report="$current -> $target"
      else
        echo "warning: could not set the Status of #$issue to $target: $error" >&2
      fi
    fi
  elif [ "$ready" = true ]; then
    note="The issue is already at \`$current\`; the review moves an issue only out of the backlog."
  fi
else
  echo "warning: could not read the Status of #$issue: $(cat "$errors/status.err")" >&2
fi
case "$shown" in
  unknown) shown_md=unknown ;;
  *) shown_md="\`$shown\`" ;;
esac
readiness=""
[ -n "$field" ] && readiness=" Readiness: \`$value\`."

body="$(jq -r --arg marker "$marker" --arg status "$shown_md" --arg readiness "$readiness" --arg note "$note" "$clean"'
  [$marker, "## Issue review", "",
   "Verdict: **\(.verdict)**. Status: \($status).\($readiness)", "",
   (.summary | clean(600)), "",
   (if $note == "" then empty else $note, "" end),
   (if (.findings | length) == 0 then empty else
     "| Check | Result | Evidence | Question |", "|---|---|---|---|",
     (.findings[:20][] | "| \(.check | clean(60)) | \(.result | clean(20)) | \(.evidence | clean(300)) | \(.question | clean(300)) |"),
     "" end),
   "Decision support: a person makes the final call and can change the Status at any time."] | join("\n")' <<< "$json")"

if [ -n "$field" ]; then
  payload="$(printf '{"issue_field_values":[{"field_id":%s,"value":"%s"}]}' "$field" "$value")"
  if ! error="$(printf '%s' "$payload" | gh api -X POST "repos/$GH_REPO/issues/$issue/issue-field-values" --input - 2>&1 >/dev/null)"; then
    echo "could not set field $field to $value on #$issue: $error" >&2
    echo "check that issueReview.fieldId is the Readiness field's id and that it has the options Backlog and Ready" >&2
    exit 1
  fi
fi

# The review's own comment from an earlier run, if any, and whether that run failed: only then is needs-human the review's to clear.
earlier="$(gh api --paginate "repos/$GH_REPO/issues/$issue/comments" | jq -s --arg m "$marker" 'add | map(select(.body | startswith($m))) | first')"
existing="$(jq -r '.id // empty' <<< "$earlier")"
was_fail="$(jq -r '(.body // "") | test("Verdict: \\*\\*fail\\*\\*")' <<< "$earlier")"
comment="$(jq -n --arg body "$body" '{body: $body}')"
if [ -n "$existing" ]; then
  printf '%s' "$comment" | gh api -X PATCH "repos/$GH_REPO/issues/comments/$existing" --input - >/dev/null
else
  printf '%s' "$comment" | gh api -X POST "repos/$GH_REPO/issues/$issue/comments" --input - >/dev/null
fi
if [ "$outcome" = fail ]; then
  gh api -X POST "repos/$GH_REPO/issues/$issue/labels" -f "labels[]=$human" >/dev/null
fi
if [ "$outcome" = pass ] && [ "$was_fail" = true ]; then
  if ! error="$(gh api -X DELETE "repos/$GH_REPO/issues/$issue/labels/$human" 2>&1 >/dev/null)"; then
    case "$error" in
      *"HTTP 404"*) ;;
      *)
        echo "could not remove $human from #$issue: $error" >&2
        exit 1
        ;;
    esac
  fi
fi
echo "#$issue: verdict $outcome, author $author has $permission access, Status $report${field:+, Readiness $value}"
