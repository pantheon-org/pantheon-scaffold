#!/usr/bin/env bash
#
# validate-retrospective.sh <report.yaml> [schema.json]
#
# Checks a project retrospective against its JSON schema and lists every problem. The required fields, allowed values and patterns are
# read from the schema, so they are written in one place. It checks the keywords listed in `known` below, and stops on any other,
# so a rule added to the schema can never pass unchecked.
#
# Exit codes: 0 valid, 1 the report is not valid, 2 usage, a missing tool or a schema it cannot check. Needs jq and mikefarah yq v4.

set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ] || [ ! -f "$1" ]; then
	echo "usage: validate-retrospective.sh <report.yaml> [schema.json]" >&2
	exit 2
fi
report="$1"
schema="${2:-$(dirname "$0")/../assets/schemas/retrospective.schema.json}"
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
if [ -n "$problems" ]; then
	printf '%s: %s\n' "$report" "${problems//$'\n'/$'\n'$report: }"
	exit 1
fi
echo "$report: valid"
