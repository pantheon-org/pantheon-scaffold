#!/usr/bin/env bash
#
# issue-review-apply.sh
#
# Applies the verdict of an issue review (#684, ADR-0060). The model that wrote the verdict ran in another job with no token; this
# script holds `issues: write` and never lets the model's text choose what is written. It checks the verdict's shape and builds the
# comment before any write, refusing text that looks like a key. Then it sets the Readiness field: `Ready` only for a passing issue
# whose author is the owner, a member or a collaborator (read from the API, never from the verdict), `Backlog` otherwise. It posts one
# comment marked <!-- pantheon-scaffold:issue-review -->, or edits it on a rerun, and on a failing verdict it adds `needs-human`.
# Run by .github/workflows/issue-review.yml.
#
# Env: GH_TOKEN, GH_REPO (owner/name)
#      ISSUE     the issue number
#      FIELD_ID  the numeric id of the organisation's Readiness field (options Backlog and Ready)
#      VERDICT   the verdict file: the model's output, whose JSON object (from its first `{` to its last `}`) is
#                {verdict: "pass"|"fail", summary, findings: [{check, result, evidence, question}]}

set -euo pipefail

: "${GH_REPO:?GH_REPO is required (owner/name)}"
issue="${ISSUE:-}"
field="${FIELD_ID:-}"
file="${VERDICT:-verdict.json}"
marker='<!-- pantheon-scaffold:issue-review -->'
human=needs-human

case "$issue" in '' | *[!0-9]*)
  echo "ISSUE must be an issue number, got '$issue'" >&2
  exit 2
  ;;
esac
case "$field" in '' | *[!0-9]*)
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

owner_type="$(gh api "repos/$GH_REPO" --jq '.owner.type')"
if [ "$owner_type" != Organization ]; then
  echo "issue fields exist only in an organisation; $GH_REPO is owned by a $owner_type" >&2
  exit 1
fi
association="$(gh api "repos/$GH_REPO/issues/$issue" --jq '.author_association')"
case "$outcome:$association" in
  pass:OWNER | pass:MEMBER | pass:COLLABORATOR) value=Ready note="" ;;
  pass:*) value=Backlog note="The review passed, but only an issue from the owner, a member or a collaborator is set Ready by the bot; a person can set it by hand." ;;
  *) value=Backlog note="A person needs to answer the gaps below; the issue is labelled \`$human\`." ;;
esac

body="$(jq -r --arg marker "$marker" --arg value "$value" --arg note "$note" "$clean"'
  [$marker, "## Issue review", "",
   "Verdict: **\(.verdict)**. Readiness: `\($value)`.", "",
   (.summary | clean(600)), "",
   (if $note == "" then empty else $note, "" end),
   (if (.findings | length) == 0 then empty else
     "| Check | Result | Evidence | Question |", "|---|---|---|---|",
     (.findings[:20][] | "| \(.check | clean(60)) | \(.result | clean(20)) | \(.evidence | clean(300)) | \(.question | clean(300)) |"),
     "" end),
   "Decision support: a person makes the final call and can change `Readiness` at any time."] | join("\n")' <<< "$json")"

payload="$(printf '{"issue_field_values":[{"field_id":%s,"value":"%s"}]}' "$field" "$value")"
if ! error="$(printf '%s' "$payload" | gh api -X POST "repos/$GH_REPO/issues/$issue/issue-field-values" --input - 2>&1 >/dev/null)"; then
  echo "could not set field $field to $value on #$issue: $error" >&2
  echo "check that issueReview.fieldId is the Readiness field's id and that it has the options Backlog and Ready" >&2
  exit 1
fi

existing="$(gh api --paginate "repos/$GH_REPO/issues/$issue/comments" --jq ".[] | select(.body | startswith(\"$marker\")) | .id" | head -n 1)"
comment="$(jq -n --arg body "$body" '{body: $body}')"
if [ -n "$existing" ]; then
  printf '%s' "$comment" | gh api -X PATCH "repos/$GH_REPO/issues/comments/$existing" --input - >/dev/null
else
  printf '%s' "$comment" | gh api -X POST "repos/$GH_REPO/issues/$issue/comments" --input - >/dev/null
fi
if [ "$outcome" = fail ]; then
  gh api -X POST "repos/$GH_REPO/issues/$issue/labels" -f "labels[]=$human" >/dev/null
fi
echo "#$issue: verdict $outcome, Readiness $value"
