#!/usr/bin/env bash
#
# apply-issue-types.sh
#
# Creates the issue types that .github/issue-types/types.json declares and the account does
# not have yet. GitHub has no importer for issue types, so this file is the declarative copy
# and this script is the way to apply it without clicking through the settings.
#
# It never updates or deletes. A type that exists with another description, colour or enabled
# state is reported as a difference and left alone, because those are account settings a
# person edits in the UI. The same goes for the issue fields: a missing one is reported with
# the path to create it, and nothing is created, because a single-select field needs colours
# and an order that this file does not carry.
#
# Needs a token that can administer the account: an organisation owner's token with admin:org,
# or the account owner's own token for a user account.
#
# Usage:  apply-issue-types.sh [--owner <login>] [--kind <org|user>] [--file <path>] [--dry-run]
# Env:    GH_TOKEN   the administrator token
#         GH_REPO    owner/name, used for the default owner

set -uo pipefail

owner="${OWNER:-}"
kind=org
file=".github/issue-types/types.json"
dry_run=0
usage="usage: apply-issue-types.sh [--owner <login>] [--kind <org|user>] [--file <path>] [--dry-run]"

while [ $# -gt 0 ]; do
  case "$1" in
  --owner)
    [ $# -ge 2 ] || {
      printf '%s\n' "$usage" >&2
      exit 2
    }
    owner="$2"
    shift 2
    ;;
  --kind)
    [ $# -ge 2 ] || {
      printf '%s\n' "$usage" >&2
      exit 2
    }
    kind="$2"
    shift 2
    ;;
  --file)
    [ $# -ge 2 ] || {
      printf '%s\n' "$usage" >&2
      exit 2
    }
    file="$2"
    shift 2
    ;;
  --dry-run)
    dry_run=1
    shift
    ;;
  -h | --help)
    printf '%s\n' "$usage"
    exit 0
    ;;
  *)
    printf 'unknown argument %s\n%s\n' "$1" "$usage" >&2
    exit 2
    ;;
  esac
done

case "$kind" in
org | user) ;;
*)
  printf -- '--kind must be org or user, not %s\n' "$kind" >&2
  exit 2
  ;;
esac

if [ -z "$owner" ]; then
  owner="${GH_REPO:-${GITHUB_REPOSITORY:-}}"
  owner="${owner%%/*}"
fi
if [ -z "$owner" ]; then
  printf 'no owner: pass --owner, or set GH_REPO or GITHUB_REPOSITORY\n' >&2
  exit 2
fi

command -v jq > /dev/null 2>&1 || {
  printf 'jq is not installed\n' >&2
  exit 2
}
command -v gh > /dev/null 2>&1 || {
  printf 'gh is not installed\n' >&2
  exit 2
}
[ -f "$file" ] || {
  printf '%s does not exist\n' "$file" >&2
  exit 2
}
jq -e '.types | type == "array"' "$file" > /dev/null 2>&1 ||
  {
    printf '%s is not a types file: it needs a types array\n' "$file" >&2
    exit 2
  }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# shellcheck disable=SC2016 # GraphQL variables, not shell ones
if [ "$kind" = org ]; then
  owner_query='query($login: String!) { organization(login: $login) { id } }'
  types_query='query($login: String!) { organization(login: $login) { issueTypes(first: 50) { nodes { name description color isEnabled } } } }'
  fields_query='query($login: String!) { organization(login: $login) { issueFields(first: 50) { nodes { __typename ... on IssueFieldText { name } ... on IssueFieldNumber { name } ... on IssueFieldDate { name } ... on IssueFieldSingleSelect { name } ... on IssueFieldMultiSelect { name } } } } }'
else
  owner_query='query($login: String!) { user(login: $login) { id } }'
  types_query='query($login: String!) { user(login: $login) { issueTypes(first: 50) { nodes { name description color isEnabled } } } }'
  fields_query='query($login: String!) { user(login: $login) { issueFields(first: 50) { nodes { __typename ... on IssueFieldText { name } ... on IssueFieldNumber { name } ... on IssueFieldDate { name } ... on IssueFieldSingleSelect { name } ... on IssueFieldMultiSelect { name } } } } }'
fi

if ! gh api graphql -f query="$owner_query" -f login="$owner" > "$tmp/owner.json" 2> "$tmp/error"; then
  printf 'cannot read %s: %s\nA token that can administer the account is required: an organisation owner token with admin:org.\n' \
    "$owner" "$(head -n 1 "$tmp/error")" >&2
  exit 1
fi
owner_id="$(jq -r '.data.organization.id // .data.user.id // empty' "$tmp/owner.json")"
if [ -z "$owner_id" ]; then
  printf 'cannot read the id of %s: is the login and --kind right?\n' "$owner" >&2
  exit 1
fi

if ! gh api graphql -f query="$types_query" -f login="$owner" > "$tmp/types.json" 2> "$tmp/error"; then
  printf 'cannot read the issue types of %s: %s\n' "$owner" "$(head -n 1 "$tmp/error")" >&2
  exit 1
fi
jq '.data.organization.issueTypes.nodes // .data.user.issueTypes.nodes // []' "$tmp/types.json" > "$tmp/live.json"

created=0
differing=0
jq -r '.types[] | [.name, (.description // ""), (.color // ""), (.isEnabled | tostring)] | @tsv' "$file" > "$tmp/declared.tsv"

# shellcheck disable=SC2016 # GraphQL variables, not shell ones
while IFS=$'\t' read -r name description color is_enabled; do
  [ -n "$name" ] || continue
  live="$(jq -c --arg name "$name" '.[] | select(.name == $name)' "$tmp/live.json")"
  if [ -z "$live" ]; then
    if [ "$dry_run" -eq 1 ]; then
      printf 'would create issue type %s\n' "$name"
    elif gh api graphql \
      -f query='mutation($ownerId: ID!, $name: String!, $description: String, $color: IssueTypeColor, $isEnabled: Boolean!) { createIssueType(input: {ownerId: $ownerId, name: $name, description: $description, color: $color, isEnabled: $isEnabled}) { issueType { id name } } }' \
      -f ownerId="$owner_id" -f name="$name" -f description="$description" -f color="$color" -F isEnabled="$is_enabled" > /dev/null; then
      printf 'created issue type %s\n' "$name"
      created=$((created + 1))
    else
      printf 'could not create issue type %s\n' "$name" >&2
      exit 1
    fi
    continue
  fi
  live_description="$(printf '%s' "$live" | jq -r '.description // ""')"
  live_color="$(printf '%s' "$live" | jq -r '.color // ""')"
  live_enabled="$(printf '%s' "$live" | jq -r '.isEnabled | tostring')"
  if [ "$live_description" != "$description" ] || [ "$live_color" != "$color" ] || [ "$live_enabled" != "$is_enabled" ]; then
    printf '::warning::issue type %s differs from %s: declared %s/%s/%s, live %s/%s/%s\n' \
      "$name" "$file" "$description" "$color" "$is_enabled" "$live_description" "$live_color" "$live_enabled"
    differing=$((differing + 1))
  fi
done < "$tmp/declared.tsv"

if ! gh api graphql -f query="$fields_query" -f login="$owner" > "$tmp/fields.json" 2> /dev/null; then
  printf 'note: could not read the issue fields of %s; skipped that comparison\n' "$owner"
else
  jq -r '.data.organization.issueFields.nodes // .data.user.issueFields.nodes // [] | .[].name' "$tmp/fields.json" > "$tmp/live-fields.txt"
  jq -r '.fields[]?.name' "$file" | while IFS= read -r field; do
    [ -n "$field" ] || continue
    if ! grep -qxF "$field" "$tmp/live-fields.txt"; then
      printf '::warning::issue field %s is missing: add it under Settings, Planning, Issue fields; the default set includes it\n' "$field"
    fi
  done
fi

printf 'issue types for %s: %s created, %s differing, %s declared\n' \
  "$owner" "$created" "$differing" "$(wc -l < "$tmp/declared.tsv" | tr -d ' ')"
exit 0
