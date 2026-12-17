#!/usr/bin/env bash
#
# check-main-ci-green.sh
#
# Refuses to merge the open release-please pull request while the latest `ci` run on `main` is not green (#523). Run by the
# release-automerge workflow before release-automerge.sh, through presets/release-automerge.pkl. A run with no release pull request has
# nothing to gate, so it exits 0 without reading main.
#
# Env: GH_TOKEN (a token that may read actions, commits and pull requests), GH_REPO (owner/name), GITHUB_STEP_SUMMARY (optional).

set -euo pipefail

: "${GH_REPO:?GH_REPO is needed}"

pr="$(gh pr list --repo "$GH_REPO" --state open --json number,headRefName \
  --jq '[.[] | select(.headRefName | startswith("release-please--branches--main"))][0].number // empty')"
if [ -z "$pr" ]; then
  echo "No open release PR; nothing to gate on main ci."
  exit 0
fi

sha="$(gh api "repos/$GH_REPO/commits/main" --jq .sha)"
run="$(gh api "repos/$GH_REPO/actions/workflows/ci.yml/runs?branch=main&event=push&per_page=1" --jq '
  .workflow_runs[0] // empty
  | [.status, (.conclusion // ""), (.html_url // ""), (.id | tostring), (.head_sha // "")]
  | join("\u001f")')"

if [ -z "$run" ]; then
  echo "::error::No ci run found for main commit $sha; not merging release PR #$pr."
  echo "- PR #$pr: no ci run found on main ($sha); not merged." >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
  exit 1
fi

IFS=$'\x1f' read -r status conclusion url id run_sha <<< "$run"
if [ "$run_sha" != "$sha" ]; then
  echo "::error::No ci run found for main commit $sha (the latest is for ${run_sha:-an unknown commit}); not merging release PR #$pr."
  echo "- PR #$pr: no ci run found on main ($sha); not merged." >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
  exit 1
fi

if [ "$status" != "completed" ] || [ "$conclusion" != "success" ]; then
  state="${conclusion:-$status}"
  echo "::error::Latest ci run on main commit $sha is $state${url:+ ($url)}; not merging release PR #$pr until main is green."
  echo "- PR #$pr: main ci is $state${url:+ ([run]($url))}; not merged." >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
  exit 1
fi

echo "Main ci is green for commit $sha (run $id)."
