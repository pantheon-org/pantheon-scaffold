#!/usr/bin/env bash
# The not-doing record, in CI. `check` gates the page; `due` only warns.
#
#   bash .github/scripts/check-not-doing.sh
#
# `check` fails when docs/not-doing.md is not what docs/not-doing.yaml renders, or when an entry is invalid. Both are defects in
# the commit under review, so the job fails, the same way `contract.schema.json` drift does.
#
# `due` exits 1 when an entry is past its review date. That is not a defect in the diff under review: it is a decision that
# needs revisiting against the world, and failing the pull request would mean blocking an unrelated change on a date, which
# teaches people to move dates without reading the entry. So it warns, writes the rows to the job summary, and passes.
#
# Reading `due`'s exit 1 as "overdue" is only safe because `check` has already loaded the file: an unreadable record fails
# there, so by the time `due` runs, exit 1 cannot mean "could not load".
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

bin=${SCAFFOLD_RELEASE_BIN:-target/debug/scaffold-release}
if [[ ! -x "$bin" ]]; then
	echo "error: $bin is not an executable; build it with: cargo build -p scaffold-release --locked" >&2
	exit 1
fi

"$bin" not-doing check

rows=$(mktemp)
errors=$(mktemp)
trap 'rm -f "$rows" "$errors"' EXIT

status=0
"$bin" not-doing due >"$rows" 2>"$errors" || status=$?

case "$status" in
0)
	echo "ok: no not-doing entry is past its review date"
	;;
1)
	echo "warning: not-doing entries are past their review date"
	cat "$errors"
	while IFS= read -r row; do
		[[ -z "$row" ]] && continue
		echo "::warning title=not-doing review::$row"
	done <"$rows"
	if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
		{
			echo "## Not-doing entries past review"
			echo
			echo "Each one is a decision to revisit in \`docs/not-doing.yaml\`, then render the page with"
			echo "\`cargo run -p scaffold-release -- not-doing render\`. Update its \`review_by\` date only after reading the row"
			echo "against the world, and close it with \`status: superseded\` when the event in \`reopen_if\` has happened."
			echo
			echo '```text'
			cat "$rows"
			echo '```'
		} >>"$GITHUB_STEP_SUMMARY"
	fi
	;;
*)
	echo "error: not-doing due exited $status" >&2
	cat "$errors" >&2
	exit "$status"
	;;
esac
