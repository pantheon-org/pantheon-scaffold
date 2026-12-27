#!/usr/bin/env bash
#
# collect-figures.sh <from> <to>
#
# Prints, as JSON, the project, figures, settings and latest_release fields of a retrospective for the days from <from> to <to>
# (YYYY-MM-DD, both included), read from GitHub for the repository of GH_REPO and from the checkout this runs in. It only reads.
#
# A figure that could not be read, or was read in part, is null and is named on standard error. It is never zero.
#
# Exit codes: 0 printed, also with nulls; 2 usage or not in a checkout.

set -euo pipefail

day='^[0-9]{4}-[0-9]{2}-[0-9]{2}$'
if [ "$#" -ne 2 ] || ! [[ "$1" =~ $day && "$2" =~ $day ]]; then
	echo "usage: collect-figures.sh <from YYYY-MM-DD> <to YYYY-MM-DD>" >&2
	exit 2
fi
from="$1" to="$2"
repo="${GH_REPO:?set GH_REPO to the repository to measure, as owner/name}"
root="$(git rev-parse --show-toplevel)" || exit 2
cd "$root"

unread() { echo "collect-figures: $1, so it is null" >&2; }

# read_json <what> <command...>: the command's output when it succeeds with one JSON value, else null.
read_json() {
	local what="$1" out
	shift
	if out="$("$@")" && jq -es 'length == 1 and .[0] != null' <<<"$out" >/dev/null 2>&1; then
		printf '%s\n' "$out"
	else
		unread "$what could not be read"
		echo null
	fi
}

# search <what> <query>: how many issues or pull requests match. A search GitHub cut short is not a count.
search() {
	read_json "$1" gh api -X GET search/issues -f q="repo:$repo $2" --jq 'if .incomplete_results then null else .total_count end'
}

# whole <what> <list> <count>: the list when it holds as many items as GitHub counts, else null.
whole() {
	local length
	length="$(jq 'length' <<<"$2")"
	if [ "$2" != null ] && [ "$length" = "$3" ]; then
		printf '%s\n' "$2"
	else
		unread "$1 is partial, $length of $3"
		echo null
	fi
}

releases() {
	gh api --paginate "repos/$repo/releases" --jq '.[] | select(.draft | not) | [.published_at, .prerelease] | @json' | jq -sc .
}

merged="$(search "merged pull requests" "is:pr is:merged merged:$from..$to")"
pulls="$(read_json "the pull request list" gh pr list --repo "$repo" --state merged --search "merged:$from..$to" --limit 1000 --json title,createdAt,mergedAt)"
pulls="$(whole "the pull request list" "$pulls" "$merged")"
completed="$(search "completed issues" "is:issue reason:completed closed:$from..$to")"
issues="$(read_json "the completed issue list" gh issue list --repo "$repo" --state closed --search "reason:completed closed:$from..$to" --limit 1000 --json body)"
# Reduced here: the bodies together are too long for a command line.
checklists="$(whole "the completed issue list" "$issues" "$completed" |
	jq -c 'if . == null then null else map(.body // "" | {listed: test("(^|\n)\\s*[-*] \\[[ xX]\\]"), unticked: test("(^|\n)\\s*[-*] \\[ \\]")}) end')"
published="$(read_json "releases" releases)"
security="$(read_json "the security settings" gh api "repos/$repo" --jq '.security_and_analysis')"
reporting="$(read_json "private vulnerability reporting" gh api "repos/$repo/private-vulnerability-reporting" --jq .enabled)"
cache="$(read_json "the Actions cache size" gh api "repos/$repo/actions/cache/usage" --jq .active_caches_size_in_bytes)"
undecided="$(search "pull requests without a review decision" "is:pr is:merged review:none merged:$from..$to")"
opened="$(search "opened issues" "is:issue created:$from..$to")"
refused="$(search "issues closed as not planned" "is:issue reason:\"not planned\" closed:$from..$to")"
open="$(search "open issues" "is:issue is:open")"
runs="repos/$repo/actions/runs?created=$from..$to&per_page=1"
failed="$(read_json "failed workflow runs" gh api "$runs&status=failure" --jq .total_count)"
unstarted="$(read_json "workflow runs that never started" gh api "$runs&status=startup_failure" --jq .total_count)"
latest="$(gh api "repos/$repo/releases/latest" --jq .tag_name)" || {
	latest=""
	unread "the latest release could not be read"
}

# Rust: a file's lines before its test module are production; test files, examples and build scripts are not. A comment is no error
# signature. xargs may start awk more than once, so each run prints its own totals and the second awk adds them up.
rust="$(git ls-files -z -- 'crates/*.rs' | xargs -0 awk '
	function flush() { if (lines > most) most = lines; lines = 0 }
	FNR == 1 { flush(); test = FILENAME ~ /\/tests\/|tests\.rs$|\/examples\/|build\.rs$/; marked = 0 }
	marked && /^[[:space:]]*(pub(\([a-z]+\))? )?mod [A-Za-z0-9_]+ \{/ { test = 1 }
	{ marked = /^[[:space:]]*#\[cfg\(test\)\]/ }
	test { tests++; next }
	{ code++; lines++ }
	!/^[[:space:]]*\/\// && /Result<.*,[[:space:]]*String>/ { errors++ }
	END { flush(); print code + 0, tests + 0, most + 0, errors + 0 }' /dev/null |
	awk '{ c += $1; t += $2; if ($3 > m) m = $3; e += $4 } END { printf "[%d,%d,%d,%d]", c, t, m, e }')"
tracked() { git ls-files -- "$@" | wc -l | tr -d ' '; }
proposed="$(git ls-files -z -- 'docs/adr/[0-9]*.md' | xargs -0 awk '/^- \*\*Status:\*\* Proposed/ { n++ } END { print n + 0 }' /dev/null)"

# shellcheck disable=SC2016 # the $names are jq variables
jq -n --arg repo "$repo" --arg commit "$(git rev-parse HEAD)" --arg from "$from" --arg to "$to" --arg latest "$latest" \
	--argjson merged "$merged" --argjson pulls "$pulls" --argjson undecided "$undecided" --argjson completed "$completed" \
	--argjson checklists "$checklists" --argjson opened "$opened" --argjson refused "$refused" --argjson open "$open" \
	--argjson published "$published" --argjson failed "$failed" --argjson unstarted "$unstarted" \
	--argjson security "$security" --argjson reporting "$reporting" --argjson cache "$cache" --argjson rust "$rust" \
	--argjson builtins "$(tracked 'pkl/Builtins/*/Builtin.pkl')" --argjson adrs "$(tracked 'docs/adr/[0-9]*.md')" \
	--argjson workflows "$(tracked '.github/workflows/*.yml' '.github/workflows/*.yaml')" --argjson proposed "$proposed" '
def tenth: . * 10 | round / 10;
def quantile($p): if . == null or length == 0 then null else sort | .[((length - 1) * $p) | floor] | tenth end;
def counted(f): if . == null then null else map(select(f)) | length end;
($pulls | if . == null then null else map(((.mergedAt | fromdate) - (.createdAt | fromdate)) / 3600) end) as $hours
| ($published | if . == null then null else map(select(.[0][0:10] >= $from and .[0][0:10] <= $to)) end) as $released
| { project: {repository: $repo, commit: $commit, period: {from: $from, to: $to}},
    figures: {
      pull_requests: {merged: $merged, breaking: ($pulls | counted(.title | test("^[a-z]+(\\([^)]*\\))?!:"))),
        without_review_decision: $undecided, median_hours_to_merge: ($hours | quantile(0.5)), p90_hours_to_merge: ($hours | quantile(0.9))},
      issues: {opened: $opened, completed: $completed, not_planned: $refused, open_now: $open,
        completed_with_checklist: ($checklists | counted(.listed)),
        completed_with_unticked_box: ($checklists | counted(.unticked))},
      releases: {published: ($released | counted(true)), still_prerelease: ($released | counted(.[1]))},
      workflow_runs: {failed: $failed, never_started: $unstarted},
      code: {rust_production_lines: $rust[0], rust_test_lines: $rust[1], largest_module_lines: $rust[2], plain_text_errors: $rust[3],
        builtins: $builtins, workflows: $workflows, adrs: $adrs, adrs_proposed: $proposed},
      actions_cache_gb: ($cache | if . == null then null else . / 1e9 | tenth end)},
    settings: {
      secret_scanning: $security.secret_scanning.status, push_protection: $security.secret_scanning_push_protection.status,
      dependabot_security_updates: $security.dependabot_security_updates.status,
      private_vulnerability_reporting: ($reporting | if . == null then null elif . then "enabled" else "disabled" end)},
    latest_release: (if $latest == "" then null else $latest end) }'
