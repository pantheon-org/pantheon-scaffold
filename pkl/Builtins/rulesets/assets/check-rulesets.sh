#!/usr/bin/env bash
#
# check-rulesets.sh
#
# Compares the repository rulesets kept as importable files under .github/rulesets/ with the live
# rulesets of the repository, and prints one ::warning:: per difference. Run by the rulesets
# workflow on a push to main, the weekly schedule and by hand. Advisory: a ruleset is a repository
# setting that a pull request cannot change, so a difference is a warning and the job stays green.
#
# Each file is compared by name, target, enforcement, the set of rule types and the required status
# check contexts. bypass_actors is not compared: an App's actor id belongs to one installation, so
# the file cannot carry it.
#
# The REST rulesets endpoints need Administration: read, which the default GITHUB_TOKEN cannot have.
# GH_TOKEN is the fine-grained token from the RULESET_READ_TOKEN secret. Without it the files are
# validated and the live comparison is skipped with one warning.
#
# Usage:  check-rulesets.sh [dir]
# Env:    GH_TOKEN              the token, from the RULESET_READ_TOKEN secret
#         GH_REPO               owner/name, or GITHUB_REPOSITORY
#         GITHUB_STEP_SUMMARY   the summary file (optional)
# Writes: ::warning:: lines and, when asked, the summary table; never a non-zero exit

set -uo pipefail

dir="${1:-.github/rulesets}"
repo="${GH_REPO:-${GITHUB_REPOSITORY:-}}"
summary="${GITHUB_STEP_SUMMARY:-}"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

warn() { printf '::warning::%s\n' "$1"; }
note() { printf '::notice::%s\n' "$1"; }

# A sorted list in a file, joined for a message. An empty list reads as "none".
csv() {
  if [ -s "$1" ]; then
    paste -sd, "$1"
  else
    printf 'none'
  fi
}

rows=()
total=0
matched=0
differing=0
missing=0
invalid=0
live=false

if [ -z "${GH_TOKEN:-}" ]; then
  warn "cannot check the live rulesets: the RULESET_READ_TOKEN secret is not set. The files were validated and the live comparison was skipped"
elif [ -z "$repo" ]; then
  warn "cannot check the live rulesets: GH_REPO or GITHUB_REPOSITORY must name owner/name"
elif gh api "repos/$repo/rulesets" > "$tmp/list.json" 2> "$tmp/error"; then
  live=true
else
  warn "cannot check the live rulesets: gh api repos/$repo/rulesets failed: $(head -n 1 "$tmp/error")"
fi

shopt -s nullglob
files=("$dir"/*.json)
shopt -u nullglob

if [ "${#files[@]}" -eq 0 ]; then
  warn "no ruleset files under $dir: nothing to compare"
fi

if [ "${#files[@]}" -gt 0 ]; then
  for file in "${files[@]}"; do
    total=$((total + 1))
    file_name="$(basename "$file")"
    if ! jq -e 'type == "object" and (.name | type == "string") and (.target | type == "string") and (.enforcement | type == "string") and (.rules | type == "array")' "$file" > /dev/null 2>&1; then
      warn "ruleset file $file_name is not a ruleset: it must be a JSON object with name, target, enforcement and rules"
      rows+=("| $file_name | invalid | a ruleset object with name, target, enforcement and rules is required |")
      invalid=$((invalid + 1))
      continue
    fi
    name="$(jq -r '.name' "$file")"

    if [ "$live" != true ]; then
      rows+=("| $name | validated | $file_name was parsed; the live comparison was skipped |")
      continue
    fi

    id="$(jq -r --arg name "$name" '[.[] | select(.name == $name)][0].id // empty' "$tmp/list.json")"
    if [ -z "$id" ]; then
      warn "ruleset \"$name\" ($file_name) is not applied: the live repository has no ruleset with that name"
      rows+=("| $name | not applied | import $file_name in Settings > Rules > Rulesets |")
      missing=$((missing + 1))
      continue
    fi
    if ! gh api "repos/$repo/rulesets/$id" > "$tmp/live.json" 2> "$tmp/error"; then
      warn "cannot read the live ruleset \"$name\" (id $id): $(head -n 1 "$tmp/error")"
      rows+=("| $name | unreadable | the live ruleset could not be read |")
      differing=$((differing + 1))
      continue
    fi

    details=""
    for field in target enforcement; do
      expected="$(jq -r --arg field "$field" '.[$field]' "$file")"
      actual="$(jq -r --arg field "$field" '.[$field] // ""' "$tmp/live.json")"
      if [ "$expected" != "$actual" ]; then
        warn "ruleset \"$name\": $field is \"$actual\" in the live ruleset and \"$expected\" in $file_name"
        details+="${details:+; }$field: \"$actual\" live, \"$expected\" in the file"
      fi
    done

    jq -r '.rules[].type' "$file" | sort -u > "$tmp/file-types"
    jq -r '.rules[]?.type' "$tmp/live.json" | sort -u > "$tmp/live-types"
    if ! cmp -s "$tmp/file-types" "$tmp/live-types"; then
      warn "ruleset \"$name\": rule types differ: the file has [$(csv "$tmp/file-types")], the live ruleset has [$(csv "$tmp/live-types")]"
      details+="${details:+; }rule types [$(csv "$tmp/file-types")] in the file, [$(csv "$tmp/live-types")] live"
    fi

    for list in file live; do
      source_file="$file"
      if [ "$list" = live ]; then source_file="$tmp/live.json"; fi
      jq -r '[.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[]? | .context] | unique | .[]' "$source_file" | sort -u > "$tmp/$list-contexts"
    done
    if ! cmp -s "$tmp/file-contexts" "$tmp/live-contexts"; then
      warn "ruleset \"$name\": required checks differ: the file has [$(csv "$tmp/file-contexts")], the live ruleset has [$(csv "$tmp/live-contexts")]"
      details+="${details:+; }required checks [$(csv "$tmp/file-contexts")] in the file, [$(csv "$tmp/live-contexts")] live"
    fi

    if [ -n "$details" ]; then
      rows+=("| $name | differs | $details |")
      differing=$((differing + 1))
    else
      rows+=("| $name | matches | none |")
      matched=$((matched + 1))
    fi
  done
fi

if [ "$live" = true ]; then
  note "$total ruleset file(s) checked: $matched match the live rulesets, $differing differ, $missing are not applied, $invalid are not a ruleset"
else
  note "$total ruleset file(s) validated; the live comparison was skipped"
fi

if [ -n "$summary" ]; then
  {
    echo "## Repository rulesets"
    echo
    if [ "${#rows[@]}" -gt 0 ]; then
      echo "| Ruleset | Result | Detail |"
      echo "| --- | --- | --- |"
      printf '%s\n' "${rows[@]}"
      echo
    fi
    if [ "$total" -eq 0 ]; then
      echo "No ruleset files under \`$dir\`."
    elif [ "$live" != true ]; then
      echo "The files were validated; the live comparison was skipped. Set the \`RULESET_READ_TOKEN\` secret (a fine-grained token with Administration: read) to compare them."
    elif [ "$differing" -eq 0 ] && [ "$missing" -eq 0 ] && [ "$invalid" -eq 0 ]; then
      echo "All $total rulesets match the live repository rulesets."
    else
      echo "$matched of $total rulesets match: $differing differ, $missing are not applied and $invalid are not a ruleset. Each difference is a warning: change the repository setting, or the file."
    fi
  } >> "$summary"
fi

exit 0
