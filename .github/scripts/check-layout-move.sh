#!/usr/bin/env bash
#
# check-layout-move.sh
#
# Fails a pull request that declares a new moved file in pkl/Moves.pkl without saying it is breaking: a consumer that keeps
# the file at its old path starts failing `check` (ADR-0074). Such a pull request carries `!` in its title and changes
# docs/adopting.md, where the Upgrading entry says what moves.
#
# Usage: check-layout-move.sh <base-sha>
# Base: the pull request's base commit; empty or all zeros means there is nothing to compare, and the check passes.
# Env: PR_TITLE, the pull request's title.
# Runs in the repository root, which must be a full clone (`fetch-depth: 0`).

set -euo pipefail

base="${1:-}"
title="${PR_TITLE:-}"

if [ -z "$base" ] || [ -z "${base//0/}" ]; then
  echo "No base commit, so there is no diff to judge."
  exit 0
fi

# An added `from =` line is a new move: a doc comment starts with `///`, and a removed or unchanged line has no `+`.
added="$(git diff "$base...HEAD" -- pkl/Moves.pkl | grep -cE '^\+[^+/]*\bfrom[[:space:]]*=' || true)"
if [ "$added" -eq 0 ]; then
  echo "No new moved file in pkl/Moves.pkl."
  exit 0
fi

failed=0
if ! printf '%s\n' "$title" | grep -qE '^[a-z]+(\([^)]*\))?!:'; then
  echo "::error::This pull request moves a file in consumer repositories, so its title carries '!', as in 'feat(layout)!: ...'."
  failed=1
fi
if git diff --quiet "$base...HEAD" -- docs/adopting.md; then
  echo "::error::This pull request moves a file in consumer repositories, so docs/adopting.md says what moves, under Upgrading."
  failed=1
fi
[ "$failed" -eq 0 ] && echo "The moved file is declared as breaking and docs/adopting.md changed."
exit "$failed"
