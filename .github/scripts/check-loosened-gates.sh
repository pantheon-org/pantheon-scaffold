#!/usr/bin/env bash
#
# check-loosened-gates.sh
#
# Fails when a branch adds a mutant exclusion to .cargo/mutants.toml without saying why. An entry in `exclude_globs` or
# `exclude_re` hides a surviving mutant from the mutation gate, and in a diff it reads like housekeeping, so a branch that
# adds one must carry a line at the start of a commit message:
#
#   Gate-Loosened: <reason>
#
# The reason is required. It is self-attested: the check makes it visible to the reviewer, it does not judge it. There is
# deliberately no label that waives it, unlike Docs drift. .agents/rules/failures.md says when an exclusion is right.
#
# The entries of both arrays are compared as sets between <base> and HEAD, so reordering, reformatting, a comment or a
# removed entry (a tightening) never fails; an entry whose text changed counts as added. Comment lines, trailing comments
# and CR line endings are ignored, and strings are read escape-aware, so `\"` or `#` inside an entry stays in it. A config
# that is missing at an end is an empty set. The other keys of the file are not read (see .agents/rules/validation.md).
#
# Usage: check-loosened-gates.sh <base>   the base commit of the pull request, or the merge base with origin/main
#
# Exit: 0 nothing added, or added with a reason; 1 added without one; 2 usage error, or nothing was compared: the base is
# not a commit, or the two lists could not be read, written or compared.

set -uo pipefail

config=".cargo/mutants.toml"

if [ "$#" -ne 1 ] || [ -z "$1" ]; then
  echo "usage: check-loosened-gates.sh <base>" >&2
  exit 2
fi
base="$1"

if ! git rev-parse --verify -q "$base^{commit}" > /dev/null; then
  echo "check-loosened-gates.sh: $base is not a commit, so nothing was compared" >&2
  exit 2
fi

# entries <rev>: the string entries of exclude_globs and exclude_re in the config at <rev>, one per line, as written.
entries() {
  local found text
  found="$(git ls-tree --full-tree --name-only "$1" -- "$config")" || return 1
  [ -n "$found" ] || return 0
  text="$(git show "$1:$config")" || return 1
  printf '%s\n' "$text" | awk '
    function scan(s,    i, c, q, j) {
      i = 1
      while (i <= length(s)) {
        c = substr(s, i, 1)
        if (c == "#") return
        if (c == "]") { inside = 0; return }
        if (c == "\"" || c == "\047") {
          q = c; j = i + 1
          while (j <= length(s)) {
            c = substr(s, j, 1)
            if (q == "\"" && c == "\\") { j += 2; continue }
            if (c == q) break
            j++
          }
          print substr(s, i, j - i + 1)
          i = j + 1
          continue
        }
        i++
      }
    }
    { sub(/\r$/, "") }
    !inside && match($0, /^[ \t]*(exclude_globs|exclude_re)[ \t]*=[ \t]*\[/) {
      inside = 1
      scan(substr($0, RSTART + RLENGTH))
      next
    }
    inside { scan($0) }
  '
}

# A step that fails leaves `added` empty, which would read as "nothing was added", so each one stops the check.
nothing_compared() {
  echo "check-loosened-gates.sh: $1, so nothing was compared" >&2
  exit 2
}

work="$(mktemp -d)" || nothing_compared "no working folder could be made"
trap 'rm -rf "$work"' EXIT
entries "$base" | sort -u > "$work/base" || nothing_compared "the entries at $base could not be listed"
entries HEAD | sort -u > "$work/head" || nothing_compared "the entries at HEAD could not be listed"
added="$(comm -13 "$work/base" "$work/head")" || nothing_compared "the two lists could not be compared"

if [ -z "$added" ]; then
  exit 0
fi

# The first Gate-Loosened line that gives a reason; `empty` is set when one gives none.
reason=""
empty=false
while IFS= read -r line; do
  text="${line#Gate-Loosened:}"
  text="${text%$'\r'}"
  text="${text#"${text%%[![:space:]]*}"}"
  text="${text%"${text##*[![:space:]]}"}"
  if [ -n "$text" ]; then
    [ -n "$reason" ] || reason="$text"
  else
    empty=true
  fi
done < <(git log --format=%B "$base"..HEAD | grep -E '^Gate-Loosened:' || true)

echo "Mutant exclusions added to $config:"
printf '%s\n' "$added" | sed 's/^/  + /'

if [ -n "$reason" ]; then
  echo "Reason (Gate-Loosened): $reason"
  exit 0
fi

echo
if [ "$empty" = true ]; then
  echo "A Gate-Loosened line in this branch gives no reason."
fi
echo "An exclusion hides a surviving mutant from the mutation gate. Add a test that kills the mutant, or say why"
echo "no test can, at the start of a line in a commit message of this branch:"
echo "  Gate-Loosened: <reason>"
exit 1
