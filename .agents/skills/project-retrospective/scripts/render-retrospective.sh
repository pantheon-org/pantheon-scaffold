#!/usr/bin/env bash
#
# render-retrospective.sh <report.yaml>
#
# Prints a retrospective or a release review as Markdown, after validate-retrospective.sh has accepted it. It writes and posts nothing.
#
# Exit codes: 0 rendered, 1 the report is not valid, 2 usage or a missing tool.

set -euo pipefail

# Silent when the report is valid; the validator's own lines and exit code when it is not.
problems="$("$(dirname "$0")/validate-retrospective.sh" "$@" 2>&1)" || {
	code=$?
	echo "$problems" >&2
	exit "$code"
}

# shellcheck disable=SC2016 # the $names are jq variables
render='
.project.repository as $repo
| def words: gsub("_"; " ") | (.[0:1] | ascii_upcase) + .[1:];
def known: if . == null then "unknown" else tostring end;
def cell: known | gsub("\\|"; "\\|") | gsub("\n"; " ");
def link: if . == null then "not tracked" else "[#\(.)](https://github.com/\($repo)/issues/\(.))" end;
def section($title; $body): "## " + $title + "\n\n" + $body;
def list(f; $empty): if length == 0 then $empty else map("- " + f) | join("\n") end;
def table($head; f):
  if length == 0 then "None."
  else (["| " + ($head | join(" | ")) + " |", "|" + ($head | map("---|") | join(""))]
    + map("| " + ([f] | map(cell) | join(" | ")) + " |")) | join("\n") end;
def findings: list("**" + .point + "** " + .evidence + " (impact " + .impact + ", " + .status + ", " + (.issue | link) + ")"; "Nothing.");
def area($title): section($title + ": " + .verdict;
  .reason + "\n\n### Strengths of the " + ($title | ascii_downcase) + "\n\n" + (.strengths | list(.; "None recorded."))
  + "\n\n### Weaknesses of the " + ($title | ascii_downcase) + "\n\n" + (.weaknesses | list(.; "None recorded.")));
def ruled: .status + ((.evidence // .reason) | if . == null then "" else ": " + . end);
def numbers: ltrimstr("v") | split("+")[0] | split("-") | (.[0] | split(".") | map(tonumber)) + [if length > 1 then 0 else 1 end];
def reached($since): if .state == "not-adopted" then "not adopted" elif .version == null or .state == "unknown" then "unknown"
  elif (.version | numbers) >= ($since | numbers) then "yes" else "no" end;
def reach: .release.previous as $since
  | if $since == null then "There is no earlier minor release.\n\n" + (.consumers | table(["Repository", "State", "Version"]; .repository, .state, .version))
    else (.consumers | map(. + {reached: reached($since)})) as $all
    | "It reached \($all | map(select(.reached == "yes")) | length) of \($all | map(select(.state == "adopted")) | length) adopters; "
      + "\($all | map(select(.reached == "unknown")) | length) could not be read.\n\n"
      + ($all | table(["Repository", "Version", "Reached"]; .repository, (if .state == "not-adopted" then "none" else .version end), .reached)) end;
def review:
[ "# Review of " + .release.version + " of " + $repo,
  "Published at " + .release.published_at + " from commit `" + .project.commit + "`. Issues rechecked at " + .rechecked_at + ".",
  .summary,
  section("Did the last round work?"; if .last_round == null then "This is the first report."
    else .last_round | (.actions | map(.status)) as $s
      | "Of the actions open in `" + .report + "`: "
        + (["done", "open", "dropped"] | map(. as $k | "\($s | map(select(. == $k)) | length) \($k)") | join(", ")) + ".\n\n"
        + (.actions | table(["Action", "Result", "Issue"]; .action, ruled, (.issue | link))) end),
  section("Did " + (.release.previous // "the release before it") + " reach the consumers?"; reach),
  section("What broke"; .broke | list("**" + .point + "** " + .evidence + " Should have caught it: " + .should_have_caught
    + " (" + (.issue | link) + ")"; "Nothing found.")),
  section("Next round"; .next_round | to_entries
    | table(["No.", "Action", "Why", "Priority", "Issue", "Decision"]; .key + 1, .value.action, .value.why, .value.priority,
        (.value | if .issue == null then "new; none found by: " + .search else .issue | link end), .value.decision)),
  section("Limits"; .limits | list(.; ""))
] | join("\n\n");
def full:
[ "# Retrospective of " + $repo + ", " + .project.period.from + " to " + .project.period.to,
  "Measured at commit `" + .project.commit + "`. Issues rechecked at " + .rechecked_at + ".",
  .summary,
  section("Act now"; .act_now | list("**" + .action + "** By " + .deadline + ". " + .evidence; "Nothing.")),
  section("Recommended actions"; .actions | to_entries
    | table(["No.", "Action", "Why", "Status", "Issue"]; .key + 1, .value.action, .value.why, (.value | ruled), (.value.issue | link))),
  section("Figures"; .figures | . as $f | [paths(type != "object") as $p
      | {name: ($p | map(words) | .[0] + (if length > 1 then ": " + (.[1] | ascii_downcase) else "" end)), value: ($f | getpath($p))}]
    | table(["Measure", "Value"]; .name, .value)),
  section("Security settings"; .settings | to_entries | table(["Setting", "State"]; (.key | words), .value)),
  section("Consumers"; "Latest release: " + (.latest_release | known) + ".\n\n"
    + (.consumers | table(["Repository", "State", "Version"]; .repository, .state, .version))),
  section("What went right"; .done_right | list("**" + .point + "** " + .evidence; "Nothing.")),
  section("What was missed"; .missed | findings),
  section("What to improve"; .improve | findings),
  (.assessment | (.shape | area("Shape")), (.health | area("Health")), (.quality | area("Quality"))),
  section("Checks"; .checks | table(["Check", "Result", "Detail"]; .check, .result, .detail)),
  section("Since the last report"; if .since_last == null then "This is the first report."
    else "Compared with `" + .since_last.report + "`.\n\n" + (.since_last.changes | list(.; "Nothing changed.")) end),
  section("Limits"; .limits | list(.; ""))
] | join("\n\n");
if .kind == "release-review" then review else full end'
yq -o=json '.' "$1" | jq -r "$render"
