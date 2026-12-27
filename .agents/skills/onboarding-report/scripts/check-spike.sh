#!/usr/bin/env bash
#
# check-spike.sh <spike number> <target repository URL>
#
# The precondition of an onboarding report: an open issue of type Spike, in the repository of GH_REPO, that names the target,
# and a target that is public. Exit codes: 0 met, 1 not met, 2 usage.

set -euo pipefail

if [ "$#" -ne 2 ]; then
	echo "usage: check-spike.sh <spike number> <target repository URL>" >&2
	exit 2
fi
spike="$1"
target="${2%/}"
slug="${target#https://github.com/}"
repo="${GH_REPO:?set GH_REPO to the repository of the Spike, as owner/name}"

refuse() {
	echo "check-spike: $1" >&2
	exit 1
}

issue="$(gh api "repos/$repo/issues/$spike")"
[ "$(jq -r '.type.name // ""' <<<"$issue")" = "Spike" ] || refuse "#$spike is not a Spike"
[ "$(jq -r .state <<<"$issue")" = "open" ] || refuse "#$spike is not open"
# The whole name, so that owner/repo is not found inside owner/repo-two.
jq -e --arg slug "$slug" '(.body // "") | ascii_downcase
	| test("github\\.com/" + ($slug | ascii_downcase | gsub("\\."; "\\.")) + "(\\.git)?($|[^a-z0-9_.-]|\\.($|[^a-z0-9_-]))")' \
	<<<"$issue" >/dev/null || refuse "#$spike does not name $target"
[ "$(gh api "repos/$slug" --jq .private)" = "false" ] || refuse "$target is private, and only public repositories are assessed"
