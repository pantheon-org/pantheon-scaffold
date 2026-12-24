#!/usr/bin/env bash
#
# arbitre-needs-look.sh <annotations>
#
# Says whether arbitre reported anything about a file the pull request changes, so the checks notice lists it (#858). arbitre lints every
# workflow, so findings on files the pull request leaves alone do not count: they are on the default branch too. Writes
# `needs_look=true` to $GITHUB_OUTPUT when one does.
#
# <annotations> is the output of `arbitre --format github`, one workflow command per finding.
# Env: GH_TOKEN (pull-requests: read), GH_REPO (owner/name), PR_NUMBER

set -euo pipefail

: "${GH_REPO:?}" "${PR_NUMBER:?}"
report="${1:?usage: arbitre-needs-look.sh <annotations>}"

found="$(sed -n -E 's/^::(warning|error) file=([^,:]+).*/\2/p' "$report" | sort -u)"
if [ -z "$found" ]; then
  echo "arbitre reported nothing."
  exit 0
fi
changed="$(gh api --paginate "repos/$GH_REPO/pulls/$PR_NUMBER/files?per_page=100" --jq '.[].filename')"
if hits="$(grep -xF -f <(printf '%s\n' "$found") <<< "$changed")"; then
  echo "arbitre reported findings on files this pull request changes:"
  echo "$hits"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "needs_look=true" >> "$GITHUB_OUTPUT"; fi
else
  echo "arbitre reported findings, none on a file this pull request changes."
fi
