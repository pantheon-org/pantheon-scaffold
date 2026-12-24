#!/usr/bin/env bash
# The CI half of the agent policy (docs/workflow-layer.md#the-agent-policy-builtin). It runs from a checkout of the base commit, under
# `pull_request_target`, and reads the pull request's commits as data: nothing from them is checked out or executed.
#
# Environment: GH_TOKEN, REPO, PR_NUMBER, BASE_SHA, HEAD_SHA, PR_AUTHOR_TYPE, ACTION, and for a push BEFORE_SHA, for a retarget BASE_CHANGED.
#
# A pull request passes when an app opened it and an app wrote every commit, when the diff flags nothing, or when it carries the policy's
# label. A push that changes what the pull request changes removes the label, so the approval covers only what was there when it was given.
set -euo pipefail

policy=${POLICY:-.scaffold/agent-policy.conf}
dir=$(dirname "$0")

if [ "${PR_AUTHOR_TYPE:-}" = Bot ]; then
  authors=$(gh api --paginate "repos/$REPO/pulls/$PR_NUMBER/commits?per_page=100" -q '.[] | .author.type // "User"')
  if [ -n "$authors" ] && ! grep -qvx Bot <<<"$authors"; then
    echo "An app opened this pull request and wrote all of its commits: exempt."
    exit 0
  fi
fi

[ -f "$policy" ] || {
  echo "::error::no policy file at $policy on the base branch"
  exit 1
}
label=$(sed -n 's/^label //p' "$policy" | tr -d '\r' | head -n 1)
label=${label:-agent-policy-approved}

fetch() {
  git -c credential.helper= -c 'credential.helper=!gh auth git-credential' fetch --quiet --no-tags origin "$@"
}
fetch "+refs/pull/$PR_NUMBER/head:refs/remotes/pull/head"
git rev-parse --verify --quiet "$HEAD_SHA^{commit}" >/dev/null || fetch "$HEAD_SHA"

# What a commit changes against the base: the new mode, the new object and the path of each file.
changes() {
  local from
  from=$(git merge-base "$BASE_SHA" "$1") || return 1
  git diff --no-renames --raw --no-abbrev "$from" "$1" | awk -F'\t' '{ split($1, m, " "); print m[2], m[4], $2 }'
}

# True when the push left the pull request's changes as they were: a rebase onto a base that did not touch the same files.
same_changes() {
  local before now
  [ -n "${BEFORE_SHA:-}" ] || return 1
  git rev-parse --verify --quiet "$BEFORE_SHA^{commit}" >/dev/null || fetch "$BEFORE_SHA" || return 1
  before=$(changes "$BEFORE_SHA") || return 1
  now=$(changes "$HEAD_SHA") || return 1
  [ "$before" = "$now" ]
}

has_label() {
  gh api --paginate "repos/$REPO/issues/$PR_NUMBER/labels?per_page=100" -q '.[].name' | grep -qxF -- "$label"
}

approved=false
if has_label; then
  approved=true
  stale=""
  if [ "${ACTION:-}" = synchronize ] && ! same_changes; then stale="new commits changed the diff"; fi
  if [ "${ACTION:-}" = reopened ]; then stale="the pull request was reopened"; fi
  if [ -n "${BASE_CHANGED:-}" ]; then stale="the base branch changed"; fi
  if [ -n "$stale" ]; then
    gh api -X DELETE "repos/$REPO/issues/$PR_NUMBER/labels/$label" >/dev/null
    echo "::notice::removed the $label label: $stale"
    approved=false
  fi
fi

status=0
findings=$(bash "$dir/check-agent-policy.sh" "$BASE_SHA" "$HEAD_SHA" "$policy") || status=$?
printf '%s\n' "$findings"

# The run's summary page holds what was flagged. Every finding starts with `flag`, so a file name cannot close the block.
summary() {
  {
    printf '### Agent Policy\n\n%s\n\n~~~~text\n' "$1"
    grep '^flag ' <<<"$findings"
    printf '~~~~\n'
  } >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
}
case "$status" in
  0) echo "Nothing flagged." ;;
  1)
    if [ "$approved" = true ]; then
      echo "Flagged, and approved by the $label label."
      summary "Flagged, and approved by the \`$label\` label."
    else
      echo "::error::the diff is flagged above. Read it, then add the $label label to approve it."
      summary "Read what is flagged below, then add the \`$label\` label to approve it."
      exit 1
    fi
    ;;
  *) exit "$status" ;;
esac
