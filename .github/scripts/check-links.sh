#!/usr/bin/env bash
# Fail on a broken link in the repository's Markdown (issue #347).
#
#   bash .github/scripts/check-links.sh            # internal links and anchors, no network (every pull request)
#   bash .github/scripts/check-links.sh offline    # the same
#   bash .github/scripts/check-links.sh online     # external http(s) links only (the weekly `links` workflow)
#
# The two modes split on where the network is. A link from one file to another, or to a heading, is the pull request's to keep
# right, so `offline` runs on every pull request. An external link breaks when a third party moves or goes down, which the
# author of an unrelated pull request cannot fix, so `online` runs on a schedule and never gates a pull request.
#
# The files are every tracked `*.md` except `CHANGELOG.md`, which release-please writes and `.rumdl.toml` also leaves out.
# `archive/` is no longer left out: the folder is gone (ADR-0063), though `.rumdl.toml` lists it until #754. lychee is pinned
# in mise.toml; `LYCHEE` names another binary. In `online` mode lychee reads `GITHUB_TOKEN` itself, which keeps github.com
# links clear of the anonymous rate limit.
#
# Exit codes: 0 every link resolves, 1 usage or setup error, 2 a broken link (lychee's own code, passed through).
set -euo pipefail

mode=${1:-offline}
case "$mode" in
offline | online) ;;
*)
  echo "usage: check-links.sh [offline|online]" >&2
  exit 1
  ;;
esac

lychee=${LYCHEE:-lychee}
if ! command -v "$lychee" > /dev/null 2>&1; then
  echo "error: $lychee is not on the PATH; install the pinned tools with: mise install --locked" >&2
  exit 1
fi

root=$(git rev-parse --show-toplevel)
cd "$root"

files=()
while IFS= read -r file; do
  case "$file" in
  CHANGELOG.md) continue ;;
  esac
  files+=("$file")
done < <(git ls-files -- '*.md')

if [[ ${#files[@]} -eq 0 ]]; then
  echo "ok: no Markdown file to check"
  exit 0
fi

if [[ "$mode" == offline ]]; then
  args=(--offline --include-fragments --root-dir "$root")
else
  # Only the external links: the internal ones are the offline mode's. A 429 is a rate limit, not a broken link.
  args=(--scheme https --scheme http --max-retries 3 --accept '200..=299,429')
fi

status=0
"$lychee" --no-progress --format compact "${args[@]}" -- "${files[@]}" || status=$?

case "$status" in
0) echo "ok: every $mode link in ${#files[@]} Markdown files resolves" ;;
2)
  echo "error: broken $mode links; fix the target or the link, then run: bash .github/scripts/check-links.sh $mode" >&2
  ;;
*) echo "error: lychee exited $status" >&2 ;;
esac
exit "$status"
