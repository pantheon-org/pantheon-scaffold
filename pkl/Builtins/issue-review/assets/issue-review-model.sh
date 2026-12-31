#!/usr/bin/env bash
#
# issue-review-model.sh
#
# Runs the model of an issue review from an empty folder with no tool (#684, ADR-0060): MODEL, then FALLBACK_MODEL once when that
# run fails (#839). The verdict is the step output `verdict`, base64, from the run that succeeded only, so nothing a failed run
# printed is applied. When every model refuses because of a usage limit, it ends green with a notice and outputs no verdict, so the
# issue stays as filed (#874). Any other failure ends red. Run by .github/workflows/repo-issue-review.yml.
#
# Env: MODEL           the model, as opencode names it
#      FALLBACK_MODEL  optional, the model run when MODEL fails
#      CONFIG          the opencode configuration, which denies every permission
#      RUNNER_TEMP     holds prompt.md; the model runs in its `review` folder
#      GITHUB_OUTPUT, GITHUB_STEP_SUMMARY (optional)
#      and the provider key, under the name opencode reads

set -euo pipefail

: "${MODEL:?MODEL is required}"
: "${CONFIG:?CONFIG is required}"
: "${RUNNER_TEMP:?RUNNER_TEMP is required}"
: "${GITHUB_OUTPUT:?GITHUB_OUTPUT is required}"

work="$RUNNER_TEMP/review"
mkdir -p "$work/home"
printf '%s' "$CONFIG" > "$work/opencode.json"
cd "$work"

# review <model>: true when the run succeeds. After a failed one, `limit` is the line that reports a usage limit, or empty.
review() {
  local status=0
  limit=""
  HOME="$work/home" opencode run --model "$1" --file "$RUNNER_TEMP/prompt.md" \
    "Review the issue in the attached file and return only the JSON object it asks for." > verdict.txt 2> error.txt || status=$?
  cat error.txt >&2
  [ "$status" -ne 0 ] || return 0
  # opencode colours its `Error:` prefix, so the colour codes go before the line is matched.
  limit="$(grep -i -m 1 '^Error: .*usage limit reached' < <(tr -d '\033' < error.txt | sed 's/\[[0-9;]*m//g') || true)"
  return 1
}

failed="" limits="" other=false
for model in "$MODEL" ${FALLBACK_MODEL:+"$FALLBACK_MODEL"}; do
  [ -z "$failed" ] || echo "::warning::The run of $failed failed; running the fallback $model."
  if review "$model"; then
    echo "verdict=$(head -c 60000 verdict.txt | base64 | tr -d '\n')" >> "$GITHUB_OUTPUT"
    exit 0
  fi
  failed="$model"
  if [ -n "$limit" ]; then
    limits="$limits${limits:+; }$model: $limit"
  else
    other=true
  fi
done

[ "$other" = false ] || exit 1
message="Issue review skipped: every model refused with a usage limit, and the issue stays as filed. Run the review again by hand when the limit resets. $limits"
# A workflow command reads %25 as %.
echo "::notice::${message//\%/%25}"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  echo "$message" >> "$GITHUB_STEP_SUMMARY"
fi
