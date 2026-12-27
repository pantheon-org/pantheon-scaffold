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

# Whether a workflow's pull_request trigger carries a non-empty paths or paths-ignore filter. An empty list is the documented opt-out
# (options.alwaysRun renders no paths key, and a Preset may set paths: []), so it does not filter. Reads the simple YAML the package renders.
workflow_is_filtered() {
  awk '
    function indent(s) { match(s, /^[ ]*/); return RLENGTH }
    BEGIN { in_on = 0; on_indent = -1; in_pr = 0; pr_indent = -1; pending = 0; filter = 0 }
    {
      if ($0 ~ /^[ ]*#/ || $0 ~ /^[ ]*$/) next
      line = $0
      ind = indent(line)
      sub(/^[ ]+/, "", line)
      if (in_on && ind <= on_indent) { in_on = 0; in_pr = 0; pending = 0 }
      if (!in_on && ind == 0 && (line == "on:" || line == "\047on\047:" || line ~ /^(on|\047on\047):[ ]/)) {
        in_on = 1; on_indent = ind; next
      }
      if (!in_on) next
      if (!in_pr && line ~ /^(\047)?pull_request(_target)?(\047)?:/) {
        in_pr = 1; pr_indent = ind
        value = line
        sub(/^(\047)?pull_request(_target)?(\047)?:/, "", value)
        if (value ~ /paths(-ignore)?:[ ]*\[[^]]+\]/) filter = 1
        next
      }
      if (in_pr && ind <= pr_indent) { in_pr = 0; pending = 0 }
      if (in_pr) {
        if (line ~ /^paths(-ignore)?:/) {
          value = line
          sub(/^paths(-ignore)?:[ ]*/, "", value)
          if (value == "[]" || value == "") { pending = 1 } else { filter = 1 }
        } else if (pending) {
          if (line ~ /^-/) filter = 1
          pending = 0
        }
      }
    }
    END { exit filter ? 0 : 1 }
  ' "$1"
}

# The jobs of a workflow, one line each, tab-separated: "C" and the job's status-check context (its name, or its id when unnamed), then
# "P" and each bash pattern of the contexts the job can report. In a pattern every ${{ }} expression of the name is "*" and the rest is
# literal; a matrix job also reports "<context> (*)", and a job that calls a reusable workflow reports "<context> / *" instead. Jobs sit at
# the first indentation under jobs:, whatever its width, and their keys one level deeper.
workflow_jobs() {
  awk '
    function indent(s) { match(s, /^[ ]*/); return RLENGTH }
    function clean(v) {
      gsub(/^[ ]+|[ ]+$/, "", v)
      if (v ~ /^\047.*\047$/ || v ~ /^".*"$/) v = substr(v, 2, length(v) - 2)
      return v
    }
    function esc(s,    out, k, c) {
      out = ""
      for (k = 1; k <= length(s); k++) {
        c = substr(s, k, 1)
        if (index("*?[]\\", c) > 0) out = out "\\"
        out = out c
      }
      return out
    }
    function pattern(s,    out, i, j) {
      out = ""
      while ((i = index(s, "${{")) > 0) {
        out = out esc(substr(s, 1, i - 1)) "*"
        s = substr(s, i + 3)
        j = index(s, "}}")
        s = (j > 0) ? substr(s, j + 2) : ""
      }
      return out esc(s)
    }
    function finish(    ctx, base) {
      if (job_id != "") {
        ctx = (job_name == "" ? job_id : job_name)
        base = pattern(ctx)
        printf "C\t%s\n", ctx
        if (uses) {
          printf "P\t%s / *\n", base
        } else {
          printf "P\t%s\n", base
          if (matrix) printf "P\t%s (*)\n", base
        }
      }
      job_id = ""; job_name = ""; uses = 0; matrix = 0; in_strategy = 0; child_ind = -1
    }
    BEGIN { in_jobs = 0; job_ind = -1; child_ind = -1; job_id = ""; job_name = ""; uses = 0; matrix = 0; in_strategy = 0 }
    {
      if ($0 ~ /^[ ]*#/ || $0 ~ /^[ ]*$/) next
      line = $0
      ind = indent(line)
      sub(/^[ ]+/, "", line)
      if (!in_jobs && ind == 0 && line == "jobs:") { in_jobs = 1; job_ind = -1; next }
      if (!in_jobs) next
      if (ind == 0) { finish(); in_jobs = 0; next }
      if (job_ind < 0) job_ind = ind
      if (ind <= job_ind) {
        finish()
        if (line ~ /^[A-Za-z0-9_-]+:$/) { job_id = line; sub(/:$/, "", job_id) }
        next
      }
      if (job_id == "") next
      if (child_ind < 0) child_ind = ind
      if (ind == child_ind) {
        in_strategy = 0
        if (line ~ /^name:/) { job_name = line; sub(/^name:[ ]*/, "", job_name); job_name = clean(job_name) }
        else if (line ~ /^uses:/) uses = 1
        else if (line ~ /^strategy:[ ]*$/) in_strategy = 1
      } else if (in_strategy && line ~ /^matrix:/) {
        matrix = 1
      }
    }
    END { finish() }
  ' "$1"
}

# Whether a workflow has a job whose status-check context (its name, or its id when unnamed) is the given context.
workflow_has_context() {
  workflow_jobs "$1" | awk -F '\t' -v context="$2" '$1 == "C" && $2 == context { found = 1 } END { exit found ? 0 : 1 }'
}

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

# The workflow key of a file name, which is what the options take: the package's file names start with a group (ADR-0084). A
# workflow of the repository's own is its own key.
workflow_key() {
  case "$1" in
    ci-mise) echo mise-ci ;;
    ci-rust) echo rust-ci ;;
    scan-secrets) echo secret-scan ;;
    # These keys start with a group already, so their file names did not change.
    pr-agent | pr-auto-rebase | pr-conflict-label | pr-issue | release-automerge | release-bump | release-command | release-dry-run | release-hold | release-please) echo "$1" ;;
    ci-* | pr-* | release-* | repo-* | scan-*) echo "${1#*-}" ;;
    *) echo "$1" ;;
  esac
}

# A required status check in a workflow that filters its pull_request trigger never reports on a pull request outside the filter, so the
# pull request waits forever. Warn about every such pairing, naming the ruleset, the workflow and the option that keeps it unfiltered.
dir="${dir%/}"
workflows_dir="${WORKFLOWS_DIR:-$(dirname "$dir")/workflows}"
workflows_dir="${workflows_dir#./}"
if [ "${#files[@]}" -gt 0 ]; then
  for file in "${files[@]}"; do
    file_name="$(basename "$file")"
    if ! jq -e 'type == "object" and (.rules | type == "array")' "$file" > /dev/null 2>&1; then
      continue
    fi
    contexts="$(jq -r '.rules[]? | select(.type == "required_status_checks") | .parameters.required_status_checks[]? | .context // empty' "$file" 2>/dev/null | sort -u)"
    while IFS= read -r context; do
      if [ -z "$context" ] || [ ! -d "$workflows_dir" ]; then
        continue
      fi
      shopt -s nullglob
      workflows=("$workflows_dir"/*.yml "$workflows_dir"/*.yaml)
      shopt -u nullglob
      for wf in ${workflows[@]+"${workflows[@]}"}; do
        if workflow_has_context "$wf" "$context" && workflow_is_filtered "$wf"; then
          wf_name="$(basename "$wf")"
          key="${wf_name%.yml}"
          key="$(workflow_key "${key%.yaml}")"
          warn "required check \"$context\" in $dir/$file_name comes from $workflows_dir/$wf_name, which is path-filtered on pull requests: set options.alwaysRun { \"$key\" } in the scaffold config and re-render, or remove the paths filter"
        fi
      done
    done <<< "$contexts"
  done
fi

# A required status check that no job of any workflow produces, because a job was removed or renamed, never reports, so every pull request
# waits for it. Warn about each one, naming the ruleset. A check pinned to an App other than GitHub Actions (integration_id 15368) is that
# App's to report, so it is left out. Without a workflows folder the jobs are not known, so nothing is checked.
if [ "${#files[@]}" -gt 0 ] && [ -d "$workflows_dir" ]; then
  shopt -s nullglob
  workflows=("$workflows_dir"/*.yml "$workflows_dir"/*.yaml)
  shopt -u nullglob
  : > "$tmp/patterns"
  for wf in ${workflows[@]+"${workflows[@]}"}; do
    workflow_jobs "$wf" | awk -F '\t' '$1 == "P" { print $2 }' >> "$tmp/patterns"
    # The agent-policy gate posts a commit status that no job is named after (ADR-0077).
    if grep -qF 'run: bash .github/scripts/agent-policy-gate.sh' "$wf"; then
      echo "Agent Policy" >> "$tmp/patterns"
    fi
  done
  for file in "${files[@]}"; do
    file_name="$(basename "$file")"
    if ! jq -e 'type == "object" and (.rules | type == "array")' "$file" > /dev/null 2>&1; then
      continue
    fi
    contexts="$(jq -r '.rules[]? | select(.type == "required_status_checks") | .parameters.required_status_checks[]? | select((.integration_id // 15368) == 15368) | .context // empty' "$file" 2>/dev/null | sort -u)"
    while IFS= read -r context; do
      if [ -z "$context" ]; then
        continue
      fi
      produced=false
      while IFS= read -r pattern; do
        # shellcheck disable=SC2053 # the pattern is matched as a pattern on purpose
        if [[ "$context" == $pattern ]]; then
          produced=true
          break
        fi
      done < "$tmp/patterns"
      if [ "$produced" = false ]; then
        warn "required check \"$context\" in $dir/$file_name is produced by no job in $workflows_dir: a job was removed or renamed, so pull requests wait for it. Remove it from the ruleset or restore the job (if an App reports it, set its integration_id)"
      fi
    done <<< "$contexts"
  done
fi

# The Release hold check blocks the merge button of a paused release only where a ruleset requires it (#988).
required=""
[ "${#files[@]}" -eq 0 ] || required="$(jq -r '.rules[]? | select(.type == "required_status_checks") | .parameters.required_status_checks[]? | .context // empty' "${files[@]}" 2> /dev/null)"
if [ "${#files[@]}" -gt 0 ] && [ -f "$workflows_dir/release-hold.yml" ] && ! grep -qxF "Release hold" <<< "$required"; then
  warn "no ruleset file under $dir requires \"Release hold\": the merge button of a paused release is not blocked. Add it to the required status checks of main"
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
