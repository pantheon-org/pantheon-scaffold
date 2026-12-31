#!/usr/bin/env bash
#
# issue-field-variables.sh
#
# Sets the repository variables PRIORITY_FIELD_ID and EFFORT_FIELD_ID, from which the workflows that open issues learn the ids of the
# organisation's Priority and Effort issue fields. The ids are looked up by the name of the field.
# Run by `mise run issue-fields:variables`, by someone whose gh login can read the organisation (the read:org scope) and write the
# variables of the repository (the repo scope and write access to it).
#
# Without --apply it only prints what would change. Running it again changes nothing.
#
# Usage:  issue-field-variables.sh [--apply]
# Env:    GH_REPO   owner/name; unset, gh reads it from the git remote
# Exit:   0 done, 1 a field or variable could not be read or written, 2 usage

set -uo pipefail

apply=false
case "$#:${1:-}" in
0:) ;;
1:--apply) apply=true ;;
*)
  echo "usage: issue-field-variables.sh [--apply]" >&2
  exit 2
  ;;
esac

# value_of <list> <name>: the second column of the row whose first column is <name>.
value_of() { awk -F '\t' -v name="$2" '$1 == name { print $2; exit }' <<< "$1"; }

if ! fields="$(gh api "orgs/{owner}/issue-fields" -q '.[] | [.name, .id] | @tsv')"; then
  echo "could not read the organisation's issue fields: the repository must belong to an organisation, and your gh login needs read:org (gh auth refresh -s read:org)" >&2
  exit 1
fi
if ! variables="$(gh api --paginate "repos/{owner}/{repo}/actions/variables?per_page=30" -q '.variables[] | [.name, .value] | @tsv')"; then
  echo "could not read the repository's variables: your gh login needs the repo scope and write access to the repository" >&2
  exit 1
fi

names=(Priority Effort)
ids=()
for name in "${names[@]}"; do
  id="$(value_of "$fields" "$name")"
  case "$id" in
  '' | *[!0-9]*)
    echo "the organisation has no issue field named $name, so nothing was changed" >&2
    exit 1
    ;;
  esac
  ids+=("$id")
done

failed=0
differs=false
for i in "${!names[@]}"; do
  id="${ids[$i]}"
  case "${names[$i]}" in
  Priority) variable=PRIORITY_FIELD_ID ;;
  *) variable=EFFORT_FIELD_ID ;;
  esac
  current="$(value_of "$variables" "$variable")"
  if [ "$current" = "$id" ]; then
    echo "$variable: already $id"
    continue
  fi
  if [ "$apply" = false ]; then
    echo "$variable: ${current:-not set} -> $id"
    differs=true
    continue
  fi
  # A variable is never empty on GitHub, so an empty value here is a variable that does not exist.
  if [ -n "$current" ]; then
    set -- -X PATCH "repos/{owner}/{repo}/actions/variables/$variable"
  else
    set -- -X POST "repos/{owner}/{repo}/actions/variables"
  fi
  if gh api --silent "$@" -f "name=$variable" -f "value=$id"; then
    echo "$variable: set to $id"
  else
    echo "could not set $variable" >&2
    failed=1
  fi
done

[ "$differs" = false ] || echo "Nothing was changed; run again with --apply to set them."
exit "$failed"
