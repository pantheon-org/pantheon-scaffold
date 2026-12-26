#!/usr/bin/env bash
#
# merge-without-agent-policy.sh <number>
#
# The escape hatch for a pull request that cannot get a green Agent Policy status, for example one that renames the workflow
# the gate on main listens for. It takes that one required check out of the live "Protect main" ruleset, squash-merges the
# pull request at the commit it checked, and puts the ruleset back on every exit, a refused merge and an interrupt included
# (`mise run pr:merge-without-agent-policy <number>`, docs: .github/rulesets/README.md). Every other required check stays.
# It is for a person: an agent never runs it (.agents/rules/pull-requests.md). It refuses inside an agent session it can
# detect, which is a reminder and no barrier.
#
# Env:   none; gh must be logged in as an account with admin access, and the current folder a clone of the repository
# Exit:  0 merged and the check required again; 1 not merged, or the check could not be put back; 2 wrong arguments

set -euo pipefail

ruleset_name="Protect main"
check="Agent Policy"
repo="repos/{owner}/{repo}"

die() {
  echo "$*" >&2
  exit 1
}

number="${1:-}"
if [ "$#" -ne 1 ] || ! [[ "$number" =~ ^[0-9]+$ ]]; then
  echo "usage: mise run pr:merge-without-agent-policy <pull request number>" >&2
  exit 2
fi
if [ -n "${CLAUDECODE:-}${OPENCODE:-}${OPENCODE_SESSION_ID:-}" ]; then
  die "Lifting a required check is a person's call: run this in your own terminal, not through an agent."
fi

dir="$(mktemp -d)"
lifted=false

required_in() {
  jq -e --arg check "$check" 'any(.rules[].parameters.required_status_checks[]?; .context == $check)' "$1" > /dev/null
}

restore() {
  local attempt
  for attempt in 1 2 3; do
    if gh api -X PUT "$repo/rulesets/$id" --input "$dir/original.json" > /dev/null &&
      gh api "$repo/rulesets/$id" > "$dir/now.json" && required_in "$dir/now.json"; then
      echo "$check is required again on \"$ruleset_name\"."
      return 0
    fi
    [ "$attempt" = 3 ] || sleep 2
  done
  return 1
}

finish() {
  local status=$?
  trap '' INT TERM HUP
  if [ "$lifted" = true ] && ! restore; then
    {
      echo "$check is STILL NOT REQUIRED on \"$ruleset_name\": every pull request can merge without it."
      echo "Put it back now: mise run rulesets:update -- --apply, on an up-to-date main."
      echo "Or add it by hand: Settings > Rules > Rulesets > $ruleset_name > Require status checks to pass."
      echo "The ruleset as it was: $dir/original.json"
    } >&2
    exit 1
  fi
  rm -rf "$dir"
  exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

gh api "$repo/pulls/$number" > "$dir/pull.json"
[ "$(jq -r .state "$dir/pull.json")" = open ] || die "#$number is not open."
[ "$(jq -r .draft "$dir/pull.json")" = false ] || die "#$number is a draft."
base="$(jq -r .base.ref "$dir/pull.json")"
[ "$base" = "$(jq -r .base.repo.default_branch "$dir/pull.json")" ] ||
  die "#$number targets $base, which \"$ruleset_name\" does not protect: merge it the normal way."
head="$(jq -r .head.sha "$dir/pull.json")"
title="$(jq -r .title "$dir/pull.json")"

id="$(gh api "$repo/rulesets" | jq -r --arg name "$ruleset_name" '[.[] | select(.name == $name)][0].id // empty')"
[ -n "$id" ] || die "No ruleset is named \"$ruleset_name\"."
gh api "$repo/rulesets/$id" > "$dir/live.json"
jq '{name, target, enforcement, conditions, bypass_actors: (.bypass_actors // []), rules}' "$dir/live.json" > "$dir/original.json"
required_in "$dir/original.json" ||
  die "\"$ruleset_name\" does not require $check now. If an earlier run left it off: mise run rulesets:update -- --apply"

# Lift the check only when it is the one thing in the way.
[ "$(gh api "$repo/compare/$base...$head" | jq -r .behind_by)" = 0 ] ||
  die "#$number is behind $base: update it, wait for its checks, then run this again."
gh api "$repo/commits/$head/status?per_page=100" > "$dir/status.json"
: > "$dir/runs.jsonl"
page=1
while :; do
  gh api "$repo/commits/$head/check-runs?filter=latest&per_page=100&page=$page" > "$dir/page.json"
  jq -c '.check_runs[]' "$dir/page.json" >> "$dir/runs.jsonl"
  [ "$(jq '.check_runs | length' "$dir/page.json")" -eq 100 ] || break
  page=$((page + 1))
done
state="$(jq -r --arg check "$check" '[.statuses[] | select(.context == $check) | .state][0] // "missing"' "$dir/status.json")"
[ "$state" != success ] || die "$check is already green on #$number: merge it the normal way."
# A context is green by its commit status, or else by the newest check run of that name.
red="$(jq -r --arg check "$check" --slurpfile status "$dir/status.json" --slurpfile runs "$dir/runs.jsonl" '
  .rules[].parameters.required_status_checks[]?.context
  | . as $name
  | select($name != $check)
  | ([$status[0].statuses[] | select(.context == $name) | .state == "success"]) as $by_status
  | ([$runs[] | select(.name == $name)] | sort_by(.id) | last) as $run
  | select(
      if ($by_status | length) > 0 then ($by_status | all) | not
      else ($run.conclusion | IN("success", "neutral", "skipped")) | not
      end)
  | "not green: \($name)"
' "$dir/original.json")"
[ -z "$red" ] || die "$red"
# With the check off, a pull request waiting only for it would merge on its own.
auto="$(gh api "$repo/pulls?state=open&per_page=100" |
  jq -r --argjson number "$number" '[.[] | select(.auto_merge != null and .number != $number) | "#\(.number)"] | join(" ")')"
[ -z "$auto" ] || die "Auto-merge is on for $auto: turn it off first, or it could merge while $check is off."

echo "#$number $title, at ${head:0:12}. $check is $state."
[ "$state" != failure ] || echo "It failed on what the diff touches: mise run pr:approve $number is the normal way through."
printf 'Lift %s, squash-merge #%s and put the check back? [y/N] ' "$check" "$number"
answer=""
read -r answer || true
if [ "$answer" != y ] && [ "$answer" != Y ]; then
  die "Nothing changed."
fi

jq --arg check "$check" '(.rules[].parameters.required_status_checks? // empty) |= map(select(.context != $check))' \
  "$dir/original.json" > "$dir/lifted.json"
# Set first: a write whose answer is lost may still have happened.
lifted=true
gh api -X PUT "$repo/rulesets/$id" --input "$dir/lifted.json" > /dev/null ||
  die "GitHub refused to change the ruleset. #$number was not merged."

# GitHub takes a moment to see that the pull request is no longer blocked.
for attempt in 1 2 3 4 5; do
  if gh api -X PUT "$repo/pulls/$number/merge" -f merge_method=squash -f "sha=$head" -f "commit_title=$title (#$number)" > /dev/null; then
    break
  fi
  [ "$attempt" = 5 ] || sleep 2
done
# The pull request says whether it merged, whatever happened to the answer above.
[ "$(gh api "$repo/pulls/$number" | jq -r .merged)" = true ] ||
  die "#$number was not merged; the message above from gh says why."
echo "Merged #$number."
