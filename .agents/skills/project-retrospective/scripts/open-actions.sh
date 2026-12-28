#!/usr/bin/env bash
#
# open-actions.sh <report.yaml>
#
# Prints, as JSON, the actions that a retrospective or a release review left open, each with its text, status and issue. For a review
# these are the items of its next round, without those the owner declined, and what was still open of the round before it. The next
# report accounts for each of them, with the text unchanged.
#
# Exit codes: 0 printed, 1 the file is not a report it can read, 2 usage.

set -euo pipefail

if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
	echo "usage: open-actions.sh <report.yaml>" >&2
	exit 2
fi

# An action without a known status is an error: skipping it would lose it without a word.
# shellcheck disable=SC2016 # the $names are jq variables
open='
def open: map(if .status == "open" then {action, status, issue}
  elif .status | IN("done", "dropped") then empty else error("an action has no known status") end);
def proposed: map(if .decision | IN("proposed", "approved") then {action, status: "open", issue}
  elif .decision == "declined" then empty else error("an item of the next round has no known decision") end);
if type != "object" then error("it is not a report")
elif .kind == "release-review" then
  (.next_round | proposed) as $next
  | (if .last_round == null then [] else .last_round.actions | open end) as $still
  | $next + ($still | map(select(. as $a | $next | any(.action == $a.action or (.issue != null and .issue == $a.issue)) | not)))
elif has("kind") then error("its kind is not known")
else .actions | open end'
if ! json="$(yq -o=json '.' "$1")" || ! list="$(jq -e "$open" <<<"$json")"; then
	echo "open-actions: $1 is not a report this script can read" >&2
	exit 1
fi
printf '%s\n' "$list"
