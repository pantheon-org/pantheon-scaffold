#!/usr/bin/env bash
#
# compare-figures.sh <earlier.yaml> <later.yaml>
#
# Prints a Markdown table of every figure of two valid retrospectives: before, now and the change. A figure that either report
# could not read has an unknown change. The periods are printed first: totals of periods of different length do not compare.
#
# Exit codes: 0 compared, 1 a report is not valid or is a release review, which has no figures, 2 usage or a missing tool.

set -euo pipefail

if [ "$#" -ne 2 ]; then
	echo "usage: compare-figures.sh <earlier.yaml> <later.yaml>" >&2
	exit 2
fi
for report in "$@"; do
	problems="$("$(dirname "$0")/validate-retrospective.sh" "$report" 2>&1)" || {
		code=$?
		echo "$problems" >&2
		exit "$code"
	}
	if [ "$(yq '.kind' "$report")" = release-review ]; then
		echo "$report is a release review, which has no figures" >&2
		exit 1
	fi
done

# shellcheck disable=SC2016 # the $names are jq variables
compare='
def known: if . == null then "unknown" else tostring end;
def change($a; $b): if $a == null or $b == null then "unknown"
  else (($b - $a) * 10 | round / 10) | if . > 0 then "+\(.)" elif . == 0 then "0" else tostring end end;
def period: .project.period | .from + " to " + .to;
. as [$old, $new]
| "Before: \($old | period). Now: \($new | period).", "", "| Measure | Before | Now | Change |", "|---|---|---|---|",
  ($new.figures | paths(type != "object") as $p | ($old.figures | getpath($p)) as $a | ($new.figures | getpath($p)) as $b
    | "| \($p | join(".")) | \($a | known) | \($b | known) | \(change($a; $b)) |")'
{
	yq -o=json '.' "$1"
	yq -o=json '.' "$2"
} | jq -rs "$compare"
