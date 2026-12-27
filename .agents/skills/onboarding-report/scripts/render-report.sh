#!/usr/bin/env bash
#
# render-report.sh <report.yaml>
#
# Prints the Markdown comment for a report, after validate-report.sh has accepted it. A zero-width space follows every @, because
# the text quotes a repository this one does not control and must not notify anyone.

set -euo pipefail

# Silent when the report is valid; the validator's own lines and exit code when it is not.
problems="$("$(dirname "$0")/validate-report.sh" "$1" 2>&1)" || {
	code=$?
	echo "$problems" >&2
	exit "$code"
}

# shellcheck disable=SC2016 # the $names are jq variables
render='
def section($title; items; line): "## " + $title + "\n\n" + (if (items | length) == 0 then "None found." else [items[] | line] | join("\n") end);
[ "<!-- onboarding-report -->",
  "# Onboarding report: " + .target.repository,
  "**Verdict: " + .verdict + "**",
  "Read at commit `" + .target.commit + "` with package " + .scaffold.package_version + " and runner " + .scaffold.runner_version + ".",
  .summary,
  section("Gaps"; .gaps; "- " + .gap + "\n  Evidence: " + .evidence),
  section("What could be ported"; .porting; "- **" + .bucket + "**: " + .item + " " + .reason),
  section("Scaffold changes"; .scaffold_changes; "- " + (if .blocking then "**blocking** " else "" end) + .change
    + (if .issue then " (#\(.issue))" else " (no issue yet)" end)),
  section("Settings no file shows"; .settings; "- " + .kind + " `" + .name + "`: " + .note),
  "## End state\n\n" + .end_state,
  section("Draft follow-up issues"; .follow_ups; "<details><summary>" + .type + ": " + .title + "</summary>\n\n" + .body + "\n\n</details>"),
  section("Not checked"; .not_checked; "- " + .)
] | join("\n\n") | gsub("@"; "@\u200b")'
yq -o=json '.' "$1" | jq -r "$render"
