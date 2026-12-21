#!/usr/bin/env bash
# The review dates of the advisory ignores in deny.toml, in CI (#703).
#
#   bash .github/scripts/check-deny-due.sh
#
# `scaffold-release deny due` exits 1 when an ignore's "Review by DD-MM-YYYY" is on or before today. That is not a defect in
# the diff under review: it is an exception to look at again, and failing the pull request would block an unrelated change on
# a date (the reasoning of the not-doing check, #320). So the rows become warnings and a job summary, and the step passes.
#
# Exit 2 is different: deny.toml could not be read, or an ignore has no review date in its reason. That is a defect in the
# file, so it fails, with the command's message saying which entry and what to write.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

bin=${SCAFFOLD_RELEASE_BIN:-target/debug/scaffold-release}
if [[ ! -x "$bin" ]]; then
	echo "error: $bin is not an executable; build it with: cargo build -p scaffold-release --locked" >&2
	exit 1
fi

rows=$(mktemp)
errors=$(mktemp)
trap 'rm -f "$rows" "$errors"' EXIT

status=0
"$bin" deny due >"$rows" 2>"$errors" || status=$?

case "$status" in
0)
	cat "$rows"
	;;
1)
	echo "warning: deny.toml advisory ignores are due for review"
	while IFS= read -r row; do
		[[ -z "$row" ]] && continue
		# A workflow command reads %, CR and LF in its message as escapes, so they are escaped first.
		row=${row//\%/%25}
		row=${row//$'\r'/%0D}
		echo "::warning title=deny.toml review::$row"
	done <"$rows"
	if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
		{
			echo "## deny.toml advisory ignores due for review"
			echo
			echo "Read each one against the world: drop the ignore when its reason no longer holds, or move the"
			echo "\"Review by DD-MM-YYYY\" at the end of its \`reason\` once the reason has been checked again."
			echo
			echo '```text'
			cat "$rows"
			echo '```'
		} >>"$GITHUB_STEP_SUMMARY"
	fi
	;;
*)
	echo "error: deny due exited $status" >&2
	cat "$errors" >&2
	exit "$status"
	;;
esac
