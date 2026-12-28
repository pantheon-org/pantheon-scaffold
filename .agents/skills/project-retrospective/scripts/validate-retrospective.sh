#!/usr/bin/env bash
#
# validate-retrospective.sh <report.yaml> [schema.json]
#
# Checks a project retrospective, or a release review when it says `kind: release-review`, against its JSON schema and lists every
# problem. The required fields, allowed values and patterns are read from the schema, so they are written in one place. It checks the
# keywords listed in `known` below, and stops on any other, so a rule added to the schema can never pass unchecked.
#
# Then it checks what the schema cannot say: a dropped action has a reason, the next round of a review is small, and a review
# accounts for every action the last report left open. A full report has to do that only when the last one is a review.
#
# Exit codes: 0 valid, 1 the report is not valid, 2 usage, a missing tool or a schema it cannot check. Needs jq and mikefarah yq v4.

set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ] || [ ! -f "$1" ]; then
	echo "usage: validate-retrospective.sh <report.yaml> [schema.json]" >&2
	exit 2
fi
report="$1"
here="$(dirname "$0")"
for tool in jq yq; do
	command -v "$tool" >/dev/null 2>&1 || {
		echo "validate-retrospective: $tool is not on the PATH" >&2
		exit 2
	}
done
# The other yq, a Python wrapper around jq, takes other flags and would make every report look like broken YAML.
if [[ "$(yq --version 2>/dev/null || true)" != *mikefarah* ]]; then
	echo "validate-retrospective: yq on the PATH is not mikefarah yq v4" >&2
	exit 2
fi

if ! json="$(yq -o=json '.' "$report" 2>&1)"; then
	echo "$report: not valid YAML: $json" >&2
	exit 1
fi

kind="$(jq -r 'if type == "object" and has("kind") then .kind | tostring else "full" end' <<<"$json")"
case "$kind" in
full) schema="retrospective" ;;
release-review) schema="$kind" ;;
*)
	echo "$report: .kind must be release-review, or left out for a full report" >&2
	exit 1
	;;
esac
schema="${2:-$here/../assets/schemas/$schema.schema.json}"

# shellcheck disable=SC2016 # the $names are jq variables
known='
def known: ["$schema", "title", "description", "type", "required", "properties", "additionalProperties", "items",
  "enum", "const", "pattern", "minLength", "minimum", "minItems"];
def schemas: ., ((.properties // {})[] | schemas), ((.items // empty) | schemas);
[schemas | keys[]] | unique - known | join(", ")'
unknown="$(jq -r "$known" "$schema")"
if [ -n "$unknown" ]; then
	echo "validate-retrospective: $schema uses keywords this script does not check: $unknown" >&2
	exit 2
fi

# shellcheck disable=SC2016 # the $names are jq variables
check='
def kind: if type == "number" and . == floor then "integer" else type end;
def at($p): "." + ($p | map(tostring) | join("."));
def check($s; $p):
  . as $v
  | (if $s | has("const") then select($v != $s.const) | "\(at($p)) must be \($s.const)" else empty end),
    (if $s | has("enum") then select($s.enum | index([$v]) | not) | "\(at($p)) must be one of \($s.enum | join(", "))" else empty end),
    (if $s | has("type") then
       if ([$s.type] | flatten | index($v | kind)) then empty
       else "\(at($p)) must be of type \([$s.type] | flatten | join(" or "))" end
     else empty end),
    (if ($v | type) == "string" then
       (select(($v | length) < ($s.minLength // 0)) | "\(at($p)) is too short"),
       (select($s.pattern != null and ($v | test($s.pattern) | not)) | "\(at($p)) does not match \($s.pattern)")
     else empty end),
    (if ($v | type) == "number" then select($s.minimum != null and $v < $s.minimum) | "\(at($p)) must be at least \($s.minimum)" else empty end),
    (if ($v | type) == "array" then
       (select(($v | length) < ($s.minItems // 0)) | "\(at($p)) needs at least \($s.minItems) item(s)"),
       (if $s.items then range($v | length) as $i | $v[$i] | check($s.items; $p + [$i]) else empty end)
     else empty end),
    (if ($v | type) == "object" then
       (($s.required // [])[] as $k | select($v | has($k) | not) | "\(at($p + [$k])) is missing"),
       ($v | keys[] as $k
        | if ($s.properties // {}) | has($k) then $v[$k] | check($s.properties[$k]; $p + [$k])
          elif $s.additionalProperties == false then "\(at($p + [$k])) is not a field of the report"
          else empty end)
     else empty end);
check($schema[0]; [])'
problems="$(jq -r --slurpfile schema "$schema" "$check" <<<"$json")"

# shellcheck disable=SC2016 # the $names are jq variables
rules='
def review: .kind == "release-review";
(if review then ["last_round", "actions"] else ["actions"] end) as $at
| ("." + ($at | join("."))) as $name
| (getpath($at) // [] | to_entries[]
    | (select(.value | .status == "dropped" and .reason == null) | "\($name).\(.key) is dropped without a reason"),
      (select($at[0] == "last_round" and .value.status == "done" and .value.evidence == null) | "\($name).\(.key) is done without evidence")),
  (select(review) | .next_round
    | (select(length > 5) | ".next_round has \(length) items, and the most is 5"),
      # An item filed since keeps its search, so it still counts as new.
      (map(select(.issue == null or .search != null)) | length | select(. > 3) | ".next_round has \(.) new issues, and the most is 3"),
      (to_entries[] | select(.value | .issue == null and .search == null) | ".next_round.\(.key) is new, but names no search"))'

# last_report_problems <named>: what is wrong with the last report this one names, and with its account of what
# that one left open.
last_report_problems() {
	local folder own day file name open named="$1"
	folder="$(dirname "$report")" own="$(basename "$report")"

	# A file name starts with its date. A report of the same day has no order, so only an earlier day counts.
	day='[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
	# shellcheck disable=SC2254,SC2231 # $day is a pattern
	case "$own" in
	$day-*)
		for file in "$folder"/$day-release-review-*.yaml "$folder"/$day-retrospective.yaml; do
			name="$(basename "$file")"
			[ -f "$file" ] && [[ "${name:0:10}" < "${own:0:10}" ]] || continue
			# A full report may leave out what an earlier full one said, as it always could.
			[ "$kind" = release-review ] || [[ "$name" = *-release-review-* ]] || continue
			case "$named" in
			$day-*) [[ "${name:0:10}" > "${named:0:10}" ]] || continue ;;
			esac
			echo "$name is newer than the last report it names"
		done
		;;
	esac

	[ -n "$named" ] || return 0
	[ "$kind" = release-review ] || [[ "$named" = *-release-review-* ]] || return 0
	if [ "$named" = "$own" ]; then
		echo "it names itself as the last report"
	elif [ ! -f "$folder/$named" ]; then
		echo "$named, the last report, is not beside this one"
	elif ! open="$("$here/open-actions.sh" "$folder/$named" 2>/dev/null)"; then
		echo "the open actions of $named could not be read"
	else
		# shellcheck disable=SC2016 # the $names are jq variables
		jq -r --argjson open "$open" --arg named "$named" '
			[(if .kind == "release-review" then .last_round.actions else .actions end)[].action] as $here
			| $open[].action | select(. as $a | $here | index([$a]) | not) | "open in \($named) and not accounted for: \(.)"' <<<"$json"
	fi
}
# The rules read fields that the schema has already accepted.
if [ -z "$problems" ]; then
	problems="$(jq -r "$rules" <<<"$json")"
	named="$(jq -r '(if .kind == "release-review" then .last_round else .since_last end).report // ""' <<<"$json")"
	last="$(last_report_problems "$named")"
	problems="$problems${problems:+${last:+$'\n'}}$last"
fi
if [ -n "$problems" ]; then
	printf '%s: %s\n' "$report" "${problems//$'\n'/$'\n'$report: }"
	exit 1
fi
echo "$report: valid"
