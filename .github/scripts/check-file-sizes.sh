#!/usr/bin/env bash
# Fails when a file the branch changed is larger than both its limit and the size it had at the base revision. A file already over
# its limit may shrink or stay the same size, and files the branch did not change are not read. Only committed work is compared.
#
#   bash .github/scripts/check-file-sizes.sh [base]     # base defaults to origin/main
#
# Limits are in .github/file-size-limits.conf. Exit 0: passed. Exit 1: a file grew past its limit. Exit 2: could not check.
# Rendered by pantheon-scaffold (options.fileSizeLimits): do not edit it here.
set -euo pipefail

base="${1:-origin/main}"
policy=".github/file-size-limits.conf"

cannot() {
  echo "check-file-sizes: $1" >&2
  exit 2
}

root="$(git rev-parse --show-toplevel 2> /dev/null)" || cannot "not a git repository"
cd "$root"
[ -f "$policy" ] || cannot "$policy is missing"

limits=()
globs=()
excludes=()
while IFS= read -r line || [ -n "$line" ]; do
  line="${line%$'\r'}"
  case "$line" in
    '' | '#'*) continue ;;
  esac
  read -r word pattern <<< "$line"
  if [ "$word" = exclude ] && [ -n "$pattern" ]; then
    excludes+=(":(exclude,glob)$pattern")
  elif [[ "$word" =~ ^[1-9][0-9]*$ ]] && [ -n "$pattern" ]; then
    limits+=("$word")
    globs+=(":(glob)$pattern")
  else
    cannot "$policy: \"$line\" is neither \"<lines> <glob>\" nor \"exclude <glob>\""
  fi
done < "$policy"
[ "${#limits[@]}" -gt 0 ] || cannot "$policy has no limit line, so nothing would be checked"

merge_base="$(git merge-base "$base" HEAD 2> /dev/null)" || cannot "no merge base with \"$base\": is it a commit, and is the history fetched?"
empty_tree="$(git hash-object -t tree /dev/null)"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The old name of each renamed file, so a move does not look like a new file.
git diff -z --name-status --find-renames --diff-filter=R "$merge_base" HEAD > "$tmp/renames" || cannot "git diff failed"
renamed_to=()
renamed_from=()
while IFS= read -r -d '' _ && IFS= read -r -d '' old && IFS= read -r -d '' new; do
  renamed_from+=("$old")
  renamed_to+=("$new")
done < "$tmp/renames"

# line_count <revision> <path>: the lines of the file, or "-" for a binary one. A diff against the empty tree counts them as git does.
line_count() {
  local stat
  stat="$(git diff --numstat --no-renames "$empty_tree" "$1" -- ":(literal)$2")" || cannot "git diff failed for $2"
  printf '%s' "${stat%%$'\t'*}"
}

failed=0
seen=$'\n'
i=0
while [ "$i" -lt "${#limits[@]}" ]; do
  limit="${limits[$i]}"
  git diff -z --name-only --no-renames --diff-filter=AMT "$merge_base" HEAD -- "${globs[$i]}" ${excludes[@]+"${excludes[@]}"} \
    > "$tmp/changed" || cannot "git diff failed for ${globs[$i]}"
  i=$((i + 1))
  while IFS= read -r -d '' path; do
    # The first line that matches a file gives its limit.
    case "$seen" in
      *$'\n'"$path"$'\n'*) continue ;;
    esac
    seen="$seen$path"$'\n'
    lines="$(line_count HEAD "$path")"
    if [ "$lines" = "-" ] || [ -z "$lines" ] || [ "$lines" -le "$limit" ]; then
      continue
    fi
    old="$path"
    j=0
    while [ "$j" -lt "${#renamed_to[@]}" ]; do
      [ "${renamed_to[$j]}" != "$path" ] || old="${renamed_from[$j]}"
      j=$((j + 1))
    done
    before="$(line_count "$merge_base" "$old")"
    if [ "$before" = "-" ] || [ -z "$before" ]; then
      before=0
    fi
    if [ "$before" -le "$limit" ]; then
      echo "$path: $lines lines, over the limit of $limit"
    elif [ "$lines" -gt "$before" ]; then
      echo "$path: $lines lines, over the $before it had at the base (limit $limit)"
    else
      continue
    fi
    failed=1
  done < "$tmp/changed"
done

if [ "$failed" -ne 0 ]; then
  echo "Split the file or shorten it. To change a limit or exclude a path, edit $policy."
  exit 1
fi
echo "check-file-sizes: no changed file grew past its limit."
