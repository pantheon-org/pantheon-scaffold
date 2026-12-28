#!/usr/bin/env bash
#
# approve-pr.sh <number> [--apply]
#
# Approves a pull request the Agent Policy gate flagged: prints what the gate's check flags, asks, and adds the policy's label
# (`mise run pr:approve <number>`). The check script and the policy are read from main, so the pull request cannot change what
# is shown. It is for a person: an agent never runs it (.agents/rules/pull-requests.md). It refuses inside an agent session it
# can detect, which is a reminder and no barrier.
#
# --apply adds the label without asking, right after printing what is flagged. Every refusal stays.
#
# Env:   none; gh must be logged in, and the current folder a clone of the repository
# Exit:  0 the label was added, or nothing is flagged; 1 it was not added; 2 wrong arguments

set -euo pipefail

usage() {
  echo "usage: mise run pr:approve <pull request number> [--apply]" >&2
  exit 2
}

number=""
apply=false
for arg in "$@"; do
  if [ "$arg" = --apply ] && [ "$apply" = false ]; then
    apply=true
  elif [[ "$arg" =~ ^[0-9]+$ ]] && [ -z "$number" ]; then
    number="$arg"
  else
    usage
  fi
done
[ -n "$number" ] || usage
if [ -n "${CLAUDECODE:-}${OPENCODE:-}${OPENCODE_SESSION_ID:-}" ]; then
  echo "This approval is a person's: run it in your own terminal, not through an agent." >&2
  exit 1
fi

pull="$(gh api "repos/{owner}/{repo}/pulls/$number")"
if [ "$(jq -r .state <<< "$pull")" != open ]; then
  echo "#$number is not open." >&2
  exit 1
fi
head="$(jq -r .head.sha <<< "$pull")"
base="$(jq -r .base.ref <<< "$pull")"

dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
git fetch -q origin main
git show FETCH_HEAD:.github/scripts/check-agent-policy.sh > "$dir/check.sh"
git show FETCH_HEAD:.scaffold/agent-policy.conf > "$dir/policy"
label="$(sed -n 's/^label //p' "$dir/policy" | tr -d '\r' | head -n 1)"
git fetch -q origin "$base"
base_sha="$(git rev-parse FETCH_HEAD)"
git fetch -q origin "refs/pull/$number/head"
if [ "$(git rev-parse FETCH_HEAD)" != "$head" ]; then
  echo "#$number changed while it was read; run this again." >&2
  exit 1
fi

status=0
bash "$dir/check.sh" "$base_sha" "$head" "$dir/policy" || status=$?
case "$status" in
0)
  echo "Nothing is flagged on #$number, so it needs no label."
  exit 0
  ;;
1) ;;
*)
  echo "The check could not judge #$number." >&2
  exit 1
  ;;
esac

if [ "$apply" = false ]; then
  printf 'Add the %s label to #%s at %s? [y/N] ' "$label" "$number" "${head:0:12}"
  answer=""
  read -r answer || true
  if [ "$answer" != y ] && [ "$answer" != Y ]; then
    echo "Not approved."
    exit 1
  fi
fi

# The approval is for the diff that was shown.
pull="$(gh api "repos/{owner}/{repo}/pulls/$number")"
if [ "$(jq -r .head.sha <<< "$pull")" != "$head" ]; then
  echo "#$number got a new commit; run this again." >&2
  exit 1
fi
# The gate judges the event of the label being added, which a label already there does not send.
if jq -e --arg label "$label" 'any(.labels[]?; .name == $label)' <<< "$pull" > /dev/null; then
  gh api -X DELETE "repos/{owner}/{repo}/issues/$number/labels/$label" > /dev/null
fi
gh api -X POST "repos/{owner}/{repo}/issues/$number/labels" -f "labels[]=$label" > /dev/null
echo "Added $label to #$number at ${head:0:12}. The Agent Policy status turns green in about a minute."
