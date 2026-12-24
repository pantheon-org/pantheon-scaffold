#!/usr/bin/env bash
#
# update-rulesets.sh
#
# Updates the live rulesets of the repository from the files in .github/rulesets/, matched by name.
# Run by `mise run rulesets:update`, by someone whose gh login has admin access to the repository.
#
# Without --apply it only prints what would change. What a file does not say is kept from the live
# ruleset: its bypass actors when the file names none (an App's actor id cannot be kept in a file),
# and the rule parameters the file does not carry. A file with no live ruleset of the same name is
# reported and not created: import it in Settings, as .github/rulesets/README.md says.
#
# Usage:  update-rulesets.sh [--apply]
# Env:    GH_REPO   owner/name; unset, gh reads it from the git remote
# Exit:   0 done, 1 a ruleset could not be compared or updated, 2 usage

set -uo pipefail

apply=false
case "$#:${1:-}" in
0:) ;;
1:--apply) apply=true ;;
*)
  echo "usage: update-rulesets.sh [--apply]" >&2
  exit 2
  ;;
esac

repo="${GH_REPO:-{owner\}/{repo\}}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The request body: the file, completed from the live ruleset.
# shellcheck disable=SC2016 # jq variables, not shell ones
body='
  $live[0] as $l
  | .bypass_actors = (if ((.bypass_actors // []) | length) > 0 then .bypass_actors else ($l.bypass_actors // []) end)
  | .conditions = (.conditions // $l.conditions)
  | if .conditions == null then del(.conditions) else . end
  | .rules |= map(
      . as $rule
      | ([$l.rules[]? | select(.type == $rule.type) | .parameters][0]) as $kept
      | if $kept == null then . else .parameters = ($kept + (.parameters // {})) end
    )
'
# What the two are compared on: the fields an update writes, in one order.
view='
  {name, target, enforcement, conditions, bypass_actors: (.bypass_actors // []),
   rules: ((.rules // []) | sort_by(.type) | map(
     if .parameters.required_status_checks then .parameters.required_status_checks |= sort_by(.context) else . end))}
'

if ! gh api "repos/$repo/rulesets" > "$tmp/list.json"; then
  echo "cannot list the rulesets: sign gh in as an account with admin access (gh auth login)" >&2
  exit 1
fi

failed=0
pending=0
shopt -s nullglob
for file in .github/rulesets/*.json; do
  if ! name="$(jq -er '.name' "$file")"; then
    echo "$file: not a ruleset, it has no name" >&2
    failed=1
    continue
  fi
  id="$(jq -r --arg name "$name" '[.[] | select(.name == $name and (.source_type // "Repository") == "Repository")][0].id // empty' "$tmp/list.json")"
  if [ -z "$id" ]; then
    echo "\"$name\": no live ruleset has this name. Import $file in Settings > Rules > Rulesets" >&2
    failed=1
    continue
  fi
  if ! gh api "repos/$repo/rulesets/$id" > "$tmp/live.json" ||
    ! jq --slurpfile live "$tmp/live.json" "$body" "$file" > "$tmp/body.json" ||
    ! jq -S "$view" "$tmp/live.json" > "$tmp/before.json" ||
    ! jq -S "$view" "$tmp/body.json" > "$tmp/after.json"; then
    echo "\"$name\": cannot compare the live ruleset with $file" >&2
    failed=1
    continue
  fi
  if cmp -s "$tmp/before.json" "$tmp/after.json"; then
    echo "\"$name\": already matches $file"
    continue
  fi
  echo "\"$name\": differs from $file"
  diff -u -L live -L "$file" "$tmp/before.json" "$tmp/after.json"
  if [ "$apply" != true ]; then
    pending=$((pending + 1))
  elif gh api --method PUT "repos/$repo/rulesets/$id" --input "$tmp/body.json" > /dev/null; then
    echo "\"$name\": updated"
  else
    echo "\"$name\": the update was refused, nothing changed" >&2
    failed=1
  fi
done

if [ "$pending" -gt 0 ]; then
  echo "$pending ruleset(s) would change. To write them, run again with --apply: mise run rulesets:update -- --apply"
fi
exit "$failed"
