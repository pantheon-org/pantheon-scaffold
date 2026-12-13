#!/usr/bin/env bash
#
# check-readme-adoption.sh
#
# Reads the repositories the README's Status section names, and checks the claims it makes about them: that each holds a
# `scaffold.pkl`, and that each is on the current release. Prints one ::warning:: per claim that no longer holds and exits
# 0, the same shape as check-rulesets.sh: a release, and another repository's commit, are not this pull request's to fix,
# so a red check would block a merge for a state the pull request cannot change.
#
# The page is the source of the list, so renaming a repository there is enough. A Status section that names none is a
# warning rather than a pass: a check that quietly finds nothing reads as coverage.
#
# Usage:  check-readme-adoption.sh [readme]
# Env:    GH_TOKEN              the token gh uses; the default GITHUB_TOKEN can read public repositories
#         GH_REPO or GITHUB_REPOSITORY   the organisation
# Writes: ::warning:: lines and a summary line; never a non-zero exit for a difference

set -uo pipefail

readme="${1:-README.md}"
org="${GH_REPO:-${GITHUB_REPOSITORY:-}}"
org="${org%%/*}"

if [ ! -f "$readme" ]; then
	echo "no README at $readme" >&2
	exit 1
fi
if ! command -v gh >/dev/null 2>&1; then
	echo "gh is not on the PATH" >&2
	exit 1
fi
if [ -z "$org" ]; then
	echo "GH_REPO or GITHUB_REPOSITORY is not set, so the organisation is unknown" >&2
	exit 1
fi

warn() { printf '::warning::%s\n' "$1"; }

# The repository names the Status section puts in backticks, once each.
# shellcheck disable=SC2016 # the backticks are Markdown, not a command substitution
repos="$(sed -n '/^## Status$/,/^## /p' "$readme" | grep -oE '`pantheon-[a-z0-9-]+`' | tr -d '`' | sort -u)"

if [ -z "$repos" ]; then
	warn "$readme names no repository in its Status section, so there was nothing to check"
	exit 0
fi

release="$(gh api "repos/$org/pantheon-scaffold/releases/latest" --jq .tag_name 2>/dev/null)"
if [ -z "$release" ]; then
	warn "the current release of $org/pantheon-scaffold could not be read, so the pinned versions were not checked"
fi

count=0
warnings=0
for repo in $repos; do
	count=$((count + 1))
	text="$(gh api -H "Accept: application/vnd.github.raw" "repos/$org/$repo/contents/scaffold.pkl" 2>/dev/null)"
	if [ -z "$text" ]; then
		warn "$repo is named in $readme but its scaffold.pkl could not be read (missing, or not visible to the token)"
		warnings=$((warnings + 1))
		continue
	fi
	pinned="$(printf '%s\n' "$text" | grep -oE 'releases/download/v[0-9]+\.[0-9]+\.[0-9]+' | head -1 | sed 's|.*/v||')"
	if [ -z "$pinned" ]; then
		warn "$repo has a scaffold.pkl that names no release it amends"
		warnings=$((warnings + 1))
		continue
	fi
	if [ -n "$release" ] && [ "v$pinned" != "$release" ]; then
		warn "$repo amends v$pinned, but the current release is $release; $readme says each named repository is on the current release"
		warnings=$((warnings + 1))
	fi
done

if [ "$warnings" -gt 0 ]; then
	echo "check-readme-adoption: $count repositories, $warnings warning(s)"
elif [ -n "$release" ]; then
	echo "check-readme-adoption: $count repositories, each on $release, each with a scaffold.pkl"
else
	echo "check-readme-adoption: $count repositories, each with a scaffold.pkl"
fi
exit 0
