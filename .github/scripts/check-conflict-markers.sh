#!/usr/bin/env bash
#
# check-conflict-markers.sh
#
# Fails when a merge-conflict marker is about to be committed, or is already
# tracked: a line that starts with seven `<` or seven `>` followed by a space or
# the end of the line, or a line of exactly seven `=`. A conflict resolved by hand
# can leave one behind in a file no other check parses (Markdown, a seed file, a
# comment), and it then lands with every check green.
#
# Staged paths are read from the index (`git grep --cached`), so the check sees
# what is being committed, not the working tree: a marker fixed on disk but not
# staged still fails, and a deleted path has nothing to check.
#
# Known limits: a Markdown heading underlined with exactly seven `=` is reported
# (lengthen or shorten the underline); the `|||||||` base marker of the diff3
# style and a line ending in CR are not matched.
#
# Rendered by pantheon-scaffold (options.conflictMarkers). Pattern from
# Nitjsefnie/Overflow (MIT), .github/workflows/ci.yml.
#
# Usage:
#   check-conflict-markers.sh -- <path>... the staged files (the hk pre-commit step)
#   check-conflict-markers.sh --tracked   every file git tracks (CI)
#
# Exit: 0 clean, 1 a marker was found, 2 usage error, 3 git could not run the search.

set -u

pattern='^(<{7}( |$)|>{7}( |$)|={7}$)'

tracked=0
paths=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --tracked)
      tracked=1
      shift
      ;;
    --)
      shift
      while [ "$#" -gt 0 ]; do
        paths+=("$1")
        shift
      done
      ;;
    -*)
      echo "check-conflict-markers.sh: unknown option $1" >&2
      echo "usage: check-conflict-markers.sh [--tracked | [--] <path>...]" >&2
      exit 2
      ;;
    *)
      paths+=("$1")
      shift
      ;;
  esac
done

if [ "$tracked" -eq 0 ] && [ "${#paths[@]}" -eq 0 ]; then
  exit 0
fi

# Search from the top of the repository: hk passes paths relative to it, and --tracked covers the whole tree.
top="$(git rev-parse --show-toplevel 2>&1)"
rc=$?
if [ "$rc" -ne 0 ]; then
  echo "check-conflict-markers.sh: git rev-parse exited $rc, so no marker was looked for: $top" >&2
  exit 3
fi
cd "$top" || exit 3

# git grep exits 0 on a match, 1 on none and above 1 when it could not search; an error read as "no match" is a false green.
if [ "$tracked" -eq 1 ]; then
  found="$(git grep -nI -E "$pattern" 2>&1)"
  rc=$?
else
  found="$(git grep --cached -nI -E "$pattern" -- "${paths[@]}" 2>&1)"
  rc=$?
fi

case "$rc" in
  0) ;;
  1) exit 0 ;;
  *)
    echo "check-conflict-markers.sh: git grep exited $rc, so no marker was looked for: $found" >&2
    exit 3
    ;;
esac

echo "Merge-conflict markers are committed:"
printf '%s\n' "$found" | sed 's/^/  /'
echo
echo "Resolve the conflict in each file above, then commit again. If a line is a Markdown"
echo "heading underlined with exactly seven '=', make the underline longer or shorter."
exit 1
