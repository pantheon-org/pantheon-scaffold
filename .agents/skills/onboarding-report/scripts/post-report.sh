#!/usr/bin/env bash
#
# post-report.sh <report.yaml>
#
# Posts a report as a comment on its Spike, in the repository of GH_REPO, or updates the comment it posted before. Nothing is
# sent unless the report is valid, the Spike still meets check-spike.sh and the comment fits GitHub's limit.

set -euo pipefail

report="${1:?usage: post-report.sh <report.yaml>}"
here="$(dirname "$0")"
repo="${GH_REPO:?set GH_REPO to the repository of the Spike, as owner/name}"

body="$("$here/render-report.sh" "$report")"
spike="$(yq '.spike' "$report")"
"$here/check-spike.sh" "$spike" "$(yq '.target.repository' "$report")"

if [ "${#body}" -gt 65000 ]; then
	echo "post-report: the report is too long for one comment (${#body} characters); shorten it" >&2
	exit 1
fi

# Only a comment of this account is updated: anyone can post the marker on a public issue.
me="$(gh api user --jq .login)"
existing="$(gh api --paginate "repos/$repo/issues/$spike/comments?per_page=100" \
	--jq ".[] | select(.user.login == \"$me\" and (.body | startswith(\"<!-- onboarding-report -->\"))) | .id")"
existing="${existing%%$'\n'*}"
if [ -n "$existing" ]; then
	jq -n --arg body "$body" '{body: $body}' | gh api -X PATCH "repos/$repo/issues/comments/$existing" --input - >/dev/null
	echo "post-report: updated the report on #$spike"
else
	jq -n --arg body "$body" '{body: $body}' | gh api -X POST "repos/$repo/issues/$spike/comments" --input - >/dev/null
	echo "post-report: posted the report on #$spike"
fi
