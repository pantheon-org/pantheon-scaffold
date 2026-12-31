#!/usr/bin/env bash
#
# agent-policy-approve.sh
#
# Answers `/approve` on a pull request (#1083): adds the Agent Policy approval label for a code owner, where adding a label by hand is
# awkward (the GitHub mobile app). Run by the agent-policy command workflow, from a checkout of the default branch, so the script,
# CODEOWNERS and the policy are that branch's. Nothing but the command is read from the comment.
#
# The command is the first line of the comment, exactly. It is refused from anyone not named on the `*` line of CODEOWNERS, for a
# comment posted through a GitHub App (an agent writing with a person's app token), and for a head that arrived after the comment.
# It cannot tell a person from a program that holds the person's own token; such a program can add the label itself.
#
# Env: GH_TOKEN (App token: the label, so the check that follows it starts), REPLY_TOKEN (the workflow token, for the reads of runs and
#      the answer), GH_REPO, PR_NUMBER, SENDER, APP_SLUG, COMMENT_AT, COMMENT_BODY.

set -euo pipefail

policy=${POLICY:-.scaffold/agent-policy.conf}
trigger=pr-agent-policy-trigger.yml

line="${COMMENT_BODY%%$'\n'*}"
if [ "${line%"${line##*[![:space:]]}"}" != "/approve" ]; then
  echo "Not the approval command; nothing to do."
  exit 0
fi

reply() { GH_TOKEN="$REPLY_TOKEN" gh api --method POST "repos/$GH_REPO/issues/$PR_NUMBER/comments" -f body="$1" > /dev/null; }
refuse() {
  echo "::notice::/approve refused: $1"
  reply "Not approved: $1."
  exit 0
}

[ -z "${APP_SLUG:-}" ] || refuse "the comment was posted through the $APP_SLUG app, and only a comment a person writes on GitHub counts"

# The owners of everything: the last `*` line of the first CODEOWNERS file GitHub would read. Teams are not expanded.
owners=""
for file in .github/CODEOWNERS CODEOWNERS docs/CODEOWNERS; do
  if [ -f "$file" ]; then
    owners="$(tr -d '\r' < "$file" | sed 's/#.*//' | awk '$1 == "*" { $1 = ""; last = $0 } END { print last }')"
    break
  fi
done
who="$(tr '[:upper:]' '[:lower:]' <<< "@$SENDER")"
grep -qxF -- "$who" < <(tr '[:upper:]' '[:lower:]' <<< "$owners" | tr -s ' \t' '\n') ||
  refuse "@$SENDER is not a code owner (the \`*\` line of CODEOWNERS)"

pull="$(gh api "repos/$GH_REPO/pulls/$PR_NUMBER" -q '[.state, .head.sha, ([.labels[].name] | join(","))] | join("\u001f")')"
IFS=$'\x1f' read -r state head labels <<< "$pull"
if [ "$state" != "open" ]; then
  echo "::notice::/approve ignored: #$PR_NUMBER is not open."
  exit 0
fi

label=""
[ ! -f "$policy" ] || label="$(sed -n 's/^label //p' "$policy" | tr -d '\r' | head -n 1)"
label="${label:-agent-policy-approved}"
if [[ ",$labels," == *",$label,"* ]]; then
  reply "This pull request is already approved: it carries the \`$label\` label."
  exit 0
fi

# When GitHub first saw this head, from the trigger workflow's runs. A head that arrived after the comment is one the person had not
# seen. Both times are GitHub's own, in the same ISO 8601 UTC form, so they compare as text.
runs="$(GH_TOKEN="$REPLY_TOKEN" gh api -X GET "repos/$GH_REPO/actions/workflows/$trigger/runs" -f head_sha="$head" -f event=pull_request \
  -f per_page=100 -q '.workflow_runs[].created_at')"
arrived="$(sort <<< "$runs" | sed '/^$/d' | head -n 1)"
[ -n "$arrived" ] || refuse "cannot tell when ${head:0:7} arrived, so comment \`/approve\` again in a minute"
[[ ! "$arrived" > "$COMMENT_AT" ]] || refuse "the branch changed after your comment. Read the new diff and comment \`/approve\` again"

gh api --method POST "repos/$GH_REPO/issues/$PR_NUMBER/labels" -f "labels[]=$label" > /dev/null
reply "Approved by @$SENDER at ${head:0:7}: added the \`$label\` label. The \`Agent Policy\` status follows."
