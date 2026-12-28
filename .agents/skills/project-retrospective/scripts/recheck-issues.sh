#!/usr/bin/env bash
#
# recheck-issues.sh <report.yaml>
#
# Reads the state of every issue and pull request the report cites, now: the `issue` fields and each #number in its text. Work goes
# on while a report is written, so an item it calls open may already be closed.
#
# Exit codes: 0 every state was read and agrees with the report, 1 one does not or could not be read, 2 usage. It changes nothing.

set -euo pipefail

if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
	echo "usage: recheck-issues.sh <report.yaml>" >&2
	exit 2
fi
json="$(yq -o=json '.' "$1")"
repo="$(jq -r .project.repository <<<"$json")"
numbers="$(jq -r '[(.. | objects | .issue? | numbers), (.. | strings | scan("(?<![\\w/&])#([0-9]+)\\b")[0] | tonumber)] | unique[]' <<<"$json")"

# What the report says of each issue, one "number status" a line. An item of a review's next round is work to do, so it says open.
said="$(jq -r '
	if .kind == "release-review" then (.last_round | if . == null then [] else .actions end)
		+ (.next_round | map(.status = if .decision == "declined" then "declined" else "open" end))
	else [.missed[], .improve[], .actions[]] end
	| map(select(.issue != null) | "\(.issue) \(.status)") | unique[]' <<<"$json")"

failed=0
for number in $numbers; do
	if ! state="$(gh api "repos/$repo/issues/$number" --jq .state)"; then
		echo "#$number could not be read"
		failed=1
		continue
	fi
	echo "#$number $state"
	# An open item needs an open issue, and a done one a closed issue. The issue of one the owner decided against may be either.
	while read -r cited status; do
		[ "$cited" = "$number" ] || continue
		case "$status:$state" in
		open:open | done:closed | dropped:* | declined:*) ;;
		*)
			echo "#$number is $state, but the report says $status"
			failed=1
			;;
		esac
	done <<<"$said"
done
exit "$failed"
