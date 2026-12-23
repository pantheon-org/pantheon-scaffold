#!/usr/bin/env bash
# shellcheck disable=SC2016 # the backticks in single quotes are Markdown, not a command
#
# cargo-deny-report.sh
#
# The scheduled and manual advisory run: checks the dependency tree against the RustSec advisories with cargo-deny.sh, and when that fails
# opens one tracking issue, or comments on the one already open, with the run URL and the output. Exits with the status of the check.
#
# Usage: cargo-deny-report.sh
# Env:   GH_TOKEN           a token with issues: write
#        GITHUB_REPOSITORY  owner/name (required)
#        RUN_URL            link to the workflow run (optional)

set -uo pipefail

TITLE="cargo-deny: new security advisories"
MAX_BYTES=50000
REPO="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}"
RUN_URL="${RUN_URL:-}"

log="$(mktemp)"
body="$(mktemp)"
trap 'rm -f "$log" "$body"' EXIT

status=0
bash "$(dirname "$0")/cargo-deny.sh" advisories > "$log" 2>&1 || status=$?
cat "$log"
[ "$status" -ne 0 ] || exit 0

{
  echo "The advisory check of cargo-deny failed (exit ${status}).${RUN_URL:+ [Run](${RUN_URL}).}"
  echo
  echo '```text'
  # Colour codes are dropped and a fence inside the output is defused; the last bytes hold the summary.
  sed -E 's/\x1b\[[0-9;]*[a-zA-Z]//g; s/```/'"'''"'/g' "$log" | tail -c "$MAX_BYTES"
  echo
  echo '```'
} > "$body"

if ! open="$(gh issue list --repo "$REPO" --state open --limit 500 --json number,title)"; then
  echo "::warning::Could not list the open issues; no issue was opened or commented on."
  exit "$status"
fi
number="$(jq -r --arg t "$TITLE" '[.[] | select(.title == $t) | .number] | min // empty' <<< "$open")"

if [ -n "$number" ]; then
  gh issue comment "$number" --repo "$REPO" --body-file "$body" || echo "::warning::Could not comment on #${number}."
else
  gh issue create --repo "$REPO" --title "$TITLE" --body-file "$body" || echo "::warning::Could not open the tracking issue."
fi
exit "$status"
