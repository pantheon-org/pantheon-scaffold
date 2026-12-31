#!/usr/bin/env bash
#
# check-action-shell.sh
#
# Runs shellcheck over the `run:` blocks of composite actions. actionlint checks
# the run blocks of workflows but not those of an action.
#
#   - Steps with a `bash` or `sh` shell are checked; other languages are not.
#   - A `${{ }}` expression is read as a plain value.
#   - The checks actionlint turns off for workflows are off here too.
#
# Usage: check-action-shell.sh [file ...]
#        With no arguments, checks .github/actions/*/action.yml.
# Needs: yq (mikefarah v4), jq and shellcheck, all preinstalled on GitHub-hosted runners.

set -uo pipefail

# A different `yq` rejects the flags below, and a broken parse would look like a clean pass.
if ! grep -q 'mikefarah' <<< "$(yq --version 2>&1)"; then
    echo "::error::check-action-shell.sh needs mikefarah yq v4 on PATH." >&2
    exit 2
fi
for tool in jq shellcheck; do
    if ! command -v "$tool" >/dev/null; then
        echo "::error::check-action-shell.sh needs $tool on PATH." >&2
        exit 2
    fi
done

if [ "$#" -gt 0 ]; then
    files=("$@")
else
    shopt -s nullglob
    files=(.github/actions/*/action.yml .github/actions/*/action.yaml)
fi

checked=0
failed=0
for file in ${files[@]+"${files[@]}"}; do
    # One JSON object per run step. Read into a variable so a yq failure stops the check instead of passing it.
    if ! steps="$(yq -o=json -I=0 '.runs.steps[] | select(has("run"))' "$file")"; then
        echo "::error file=${file}::yq could not parse the file." >&2
        exit 2
    fi
    while IFS= read -r step; do
        [ -z "$step" ] && continue
        shell="$(jq -r '.shell // "" | split(" ")[0] // ""' <<<"$step")"
        case "$shell" in
        bash | sh) ;;
        *) continue ;;
        esac
        checked=$((checked + 1))
        if ! jq -r '.run' <<<"$step" \
            | sed -E 's/\$\{\{([^}]|\}[^}])*\}\}/_expression_/g' \
            | shellcheck --shell="$shell" --exclude=SC1091,SC2043,SC2050,SC2153,SC2154,SC2157,SC2194 -; then
            name="$(jq -r '.name // .id // "(unnamed)"' <<<"$step")"
            echo "::error file=${file}::shellcheck fails the run block of the step \"${name}\"."
            failed=1
        fi
    done <<<"$steps"
done

if [ "$failed" -eq 0 ]; then
    blocks=blocks
    [ "$checked" -ne 1 ] || blocks=block
    echo "${checked} run ${blocks} passed shellcheck."
fi
exit "$failed"
