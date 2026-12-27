#!/usr/bin/env bash
#
# consumer-versions.sh <owner/repo>...
#
# Prints, as JSON, the package version each repository's scaffold config pins on its default branch. A repository without a config
# is not-adopted. One that could not be read is unknown and named on standard error, so a failed read never looks like an answer.

set -euo pipefail

if [ "$#" -eq 0 ]; then
	echo "usage: consumer-versions.sh <owner/repo>..." >&2
	exit 2
fi
errors="$(mktemp)"
trap 'rm -f "$errors"' EXIT

# read_version <owner/repo>: sets $state and $version.
read_version() {
	local path text
	state=unknown version=""
	gh api "repos/$1" --silent 2>"$errors" || return 0
	for path in .scaffold/config.pkl .scaffold.pkl scaffold.pkl; do
		if text="$(gh api "repos/$1/contents/$path" -H 'Accept: application/vnd.github.raw' 2>"$errors")"; then
			version="$(sed -nE 's/.*pantheon-scaffold@([0-9][0-9A-Za-z.-]*).*/\1/p' <<<"$text" | sed -n 1p)"
			if [ -n "$version" ]; then state=adopted; else echo "$path names no package version" >"$errors"; fi
			return 0
		fi
		grep -q 'HTTP 404' "$errors" || return 0
	done
	state=not-adopted
}

for repo in "$@"; do
	read_version "$repo"
	[ "$state" != unknown ] || echo "consumer-versions: $repo could not be read: $(tail -n 1 "$errors")" >&2
	jq -n --arg r "$repo" --arg s "$state" --arg v "$version" '{repository: $r, state: $s, version: (if $v == "" then null else $v end)}'
done | jq -s .
