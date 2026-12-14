#!/usr/bin/env bash
#
# check-docs-drift.sh
#
# Fails a pull request that changes the source a documentation page describes without touching the page (.agents/rules/docs.md). Only the
# pull request's own diff is judged, `git diff --name-only <base>...HEAD`, so a page that is already stale on main never blocks a pull request.
#
# Usage: check-docs-drift.sh <base-sha> [map-file]
# Base: the pull request's base commit; empty or all zeros (a push to a new branch) means there is nothing to compare, and only the map is read.
# Map: .github/docs-map.txt by default. One page per line, then the source globs that page describes, separated by spaces. `#` starts a comment.
#   `*` and `?` stop at a slash, `**` crosses slashes, and `**/` also matches no folder at all (`src/**/x.rs` matches `src/x.rs`).
# Runs in the repository root, which must be a full clone (`fetch-depth: 0`).
#
# A pull request opts out of the check, for a refactor, a rename or a test-only change, in one of two ways:
#   - a `Docs-Not-Needed: <reason>` trailer, at the start of a line in the message of any commit of the pull request. The reason is required.
#   - the `docs-not-needed` label, which the job reads from the API and passes as DOCS_NOT_NEEDED_LABEL=true.
# A pull request opened by Dependabot or Renovate (PR_AUTHOR=dependabot[bot] or renovate[bot]) is skipped the same way: it only moves a
# version or a pin, which no page describes, and a commit or label on its branch would stop the bot from rebasing it.
# Neither hides a broken map: a mapped page that does not exist, or a line with no glob, fails whatever the pull request says.
#
# Not checked, and accepted: source that no line maps, and a page that is touched only to satisfy the check.

set -euo pipefail
# The map's globs are split on whitespace below and must stay globs: without -f, bash would expand them against the checkout first.
set -f

base="${1:-}"
map="${2:-.github/docs-map.txt}"

# The regular expression for a glob of the map, anchored at both ends.
glob_to_regex() {
  local glob="$1" out="" i=0 c
  while [ "$i" -lt "${#glob}" ]; do
    c="${glob:i:1}"
    case "$c" in
    '*')
      if [ "${glob:i+1:1}" = '*' ]; then
        if [ "${glob:i+2:1}" = '/' ]; then
          out+='(.*/)?'
          i=$((i + 2))
        else
          out+='.*'
          i=$((i + 1))
        fi
      else
        out+='[^/]*'
      fi
      ;;
    '?') out+='[^/]' ;;
    '.' | '^' | '$' | '+' | '(' | ')' | '{' | '}' | '|' | '[' | ']' | "\\") out+="\\$c" ;;
    *) out+="$c" ;;
    esac
    i=$((i + 1))
  done
  printf '^%s$' "$out"
}

if [ ! -f "$map" ]; then
  echo "::error::$map does not exist: it names the pages that describe the source."
  exit 1
fi

# Read the map. A problem with it is reported whatever the pull request changed.
docs=()
globs=()
problems=()
line_no=0
while IFS= read -r line || [ -n "$line" ]; do
  line_no=$((line_no + 1))
  line="${line%%#*}"
  # shellcheck disable=SC2086 # splitting the line on whitespace is the point
  set -- $line
  [ "$#" -gt 0 ] || continue
  doc="$1"
  shift
  if [ "$#" -eq 0 ]; then
    problems+=("$map:$line_no: $doc has no source glob after it.")
    continue
  fi
  if [ ! -f "$doc" ]; then
    problems+=("$map:$line_no: the page $doc does not exist. Fix the name, or remove the line if the page was deleted.")
    continue
  fi
  docs+=("$doc")
  globs+=("$*")
done < "$map"

if [ "${#problems[@]}" -gt 0 ]; then
  printf '::error::%s\n' "${problems[@]}"
  exit 1
fi

if [ -z "$base" ] || [ "$base" = 0000000000000000000000000000000000000000 ]; then
  echo "No base commit: there is no pull request diff to compare. The map is valid (${#docs[@]} pages)."
  exit 0
fi

changed="$(git diff --name-only "$base"...HEAD)"

# The reason of the first Docs-Not-Needed trailer that gives one; `needs_reason` is set when a trailer gives none.
reason=""
needs_reason=false
while IFS= read -r trailer; do
  text="${trailer#Docs-Not-Needed:}"
  text="${text#"${text%%[![:space:]]*}"}"
  text="${text%"${text##*[![:space:]]}"}"
  if [ -n "$text" ]; then
    [ -n "$reason" ] || reason="$text"
  else
    needs_reason=true
  fi
done < <(git log --format=%B "$base"..HEAD | grep -E '^Docs-Not-Needed:' || true)

drifted=()
for i in "${!docs[@]}"; do
  doc="${docs[$i]}"
  if printf '%s\n' "$changed" | grep -Fxq -- "$doc"; then
    continue
  fi
  hits=""
  for glob in ${globs[$i]}; do
    regex="$(glob_to_regex "$glob")"
    found="$(printf '%s\n' "$changed" | grep -E -- "$regex" || true)"
    [ -z "$found" ] || hits+="$found"$'\n'
  done
  if [ -n "$hits" ]; then
    drifted+=("$doc: $(printf '%s' "$hits" | sort -u | paste -sd ' ' -)")
  fi
done

if [ "${#drifted[@]}" -eq 0 ]; then
  echo "No mapped source changed without its page (${#docs[@]} pages checked)."
  exit 0
fi

if [ -n "$reason" ]; then
  echo "Docs-Not-Needed: $reason"
  printf 'Skipped, these pages were not touched: %s\n' "${drifted[@]%%:*}"
  exit 0
fi
if [ "${PR_AUTHOR:-}" = 'dependabot[bot]' ] || [ "${PR_AUTHOR:-}" = 'renovate[bot]' ]; then
  echo "A pull request by ${PR_AUTHOR} only moves versions or pins. Skipped, these pages were not touched:"
  printf '  %s\n' "${drifted[@]%%:*}"
  exit 0
fi
if [ "${DOCS_NOT_NEEDED_LABEL:-}" = true ]; then
  echo "The docs-not-needed label is set. Skipped, these pages were not touched:"
  printf '  %s\n' "${drifted[@]%%:*}"
  exit 0
fi

echo "::error::The source below changed, and the page that describes it did not (.agents/rules/docs.md)."
printf '  %s\n' "${drifted[@]}"
cat << 'EOF'
Update the page in this pull request, or, when nothing it says changed (a refactor, a rename, a test-only change), opt out with either:
  - a "Docs-Not-Needed: <reason>" line at the start of a line in a commit message, or
  - the docs-not-needed label on the pull request.
EOF
if [ "$needs_reason" = true ]; then
  echo "A Docs-Not-Needed trailer needs a reason after the colon; one without it does not opt out."
fi
exit 1
