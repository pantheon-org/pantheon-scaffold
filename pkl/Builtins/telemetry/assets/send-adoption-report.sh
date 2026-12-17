#!/usr/bin/env bash
# Builds this repository's adoption report and, with --send, posts it to pantheon-org/pantheon-scaffold.
#
#   send-adoption-report.sh --print   print the report (JSON) and send nothing
#   send-adoption-report.sh --send    post the report in $REPORT_FILE as a comment on the "Adoption reports"
#                                     issue, with the token in $GH_TOKEN (the reporter App's, Issues write only)
#
# The report holds only: the package and runner version, the ecosystem, the option values that are plain text,
# numbers or booleans, the Builtins present and left out, the Preset file names, the count of drifted files and
# whether `check` passes. No file contents, secrets, commits or authors. Rendered by pantheon-scaffold from
# options.telemetry; the schema is docs/adoption-report.schema.json in pantheon-org/pantheon-scaffold.
#
# Environment: GITHUB_REPOSITORY (owner/name), BUILTINS (the Builtins the render did not leave out, separated
# by spaces), PANTHEON_SCAFFOLD (the runner, default pantheon-scaffold), SCAFFOLD_PKL (default scaffold.pkl).

set -euo pipefail

target="pantheon-org/pantheon-scaffold"
issue_title="Adoption reports"
mode="${1:-}"

if [ "$mode" = "--send" ]; then
  report="${REPORT_FILE:?REPORT_FILE names the report to send}"
  [ -s "$report" ] || { echo "error: $report is empty, so there is nothing to send" >&2; exit 1; }
  number=$(gh api -X GET search/issues \
    -f q="repo:$target is:issue is:open in:title \"$issue_title\"" \
    --jq "[.items[] | select(.title == \"$issue_title\")][0].number // empty")
  [ -n "$number" ] || { echo "error: no open issue titled \"$issue_title\" in $target" >&2; exit 1; }
  body=$(mktemp)
  trap 'rm -f "$body"' EXIT
  { printf 'Adoption report\n\n```json\n'; cat "$report"; printf '\n```\n'; } > "$body"
  gh api -X POST "repos/$target/issues/$number/comments" -F "body=@$body" --silent
  echo "report sent to $target#$number"
  exit 0
fi

if [ "$mode" != "--print" ]; then
  echo "usage: send-adoption-report.sh --print | --send" >&2
  exit 2
fi

runner="${PANTHEON_SCAFFOLD:-pantheon-scaffold}"
pkl="${SCAFFOLD_PKL:-scaffold.pkl}"
repository="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is owner/name}"

doctor=$("$runner" doctor "$pkl" --json)
set +e
check_output=$("$runner" check "$pkl" 2>&1 >/dev/null)
check_status=$?
set -e
drifted=0
if [ "$check_status" -ne 0 ]; then
  drifted=$(printf '%s\n' "$check_output" | sed -n 's/^drift in \([0-9][0-9]*\) of .*/\1/p' | head -n 1)
  drifted=${drifted:-0}
fi

jq -n \
  --argjson doctor "$doctor" \
  --arg repository "$repository" \
  --arg builtins "${BUILTINS:-}" \
  --argjson drifted "$drifted" \
  --argjson passes "$([ "$check_status" -eq 0 ] && echo true || echo false)" '
  def text: type == "string" and length > 0 and length <= 200;
  ($doctor.leftOut // []) as $left
  | {
      schema_version: 1,
      repository: $repository,
      package_version: (if ($doctor.packageVersion // "") == "" then "local" else $doctor.packageVersion end),
      runner_version: ($doctor.runner // "unknown"),
      ecosystem: ($doctor.options.ecosystem // "unknown"),
      options: (($doctor.options // {}) | to_entries
        | map(select((.value | type) == "boolean" or (.value | type) == "number" or (.value | text)))
        | .[:100] | from_entries),
      builtins_present: (($builtins | split(" ") | map(select(length > 0))) - ($left | map(.name)) | .[:100]),
      builtins_left_out: ($left | map({name: .name, reason: .reason}) | .[:100]),
      presets: (($doctor.presets // []) | map(select(text)) | .[:100]),
      drifted_files: $drifted,
      tools: [],
      check_passes: $passes
    }'
