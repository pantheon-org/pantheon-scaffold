#!/usr/bin/env bash
#
# check-consumer-impact.sh
#
# Fails a pull request that changes what consumer repositories receive (the package under pkl/, or the runner's
# crates/scaffold-core/src and crates/scaffold-cli/src) without a `Consumer-Impact:` line in its description.
# .agents/rules/consumer-impact.md says what the line answers: a change that reaches consumers ships with enforcement,
# a warning and a migration path, so the line names the issue whose `## Consumer impact` section says how, or says
# `none: <reason>`. The check reads only that the question was answered, not whether the answer is right; review does that.
#
# Usage: check-consumer-impact.sh <base-sha>
# Base: the pull request's base commit; empty or all zeros means there is nothing to compare, and the check passes.
# Env: PR_BODY, the pull request's description; PR_AUTHOR, its author. A pull request opened by a bot (an author ending in
# `[bot]`: Dependabot, Renovate, release-please, the pin update) is skipped, because it only moves a version or a pin.
# Runs in the repository root, which must be a full clone (`fetch-depth: 0`).

set -euo pipefail

base="${1:-}"
body="${PR_BODY:-}"
author="${PR_AUTHOR:-}"

if [ -z "$base" ] || [ -z "${base//0/}" ]; then
  echo "No base commit, so there is no diff to judge."
  exit 0
fi

case "$author" in
*'[bot]')
  echo "Opened by $author, which only moves a version or a pin: skipped."
  exit 0
  ;;
esac

changed=()
while IFS= read -r path; do
  case "$path" in
  pkl/* | crates/scaffold-core/src/* | crates/scaffold-cli/src/*) changed+=("$path") ;;
  esac
done < <(git diff --name-only "$base...HEAD")

if [ "${#changed[@]}" -eq 0 ]; then
  echo "No package or runner source changed, so consumers receive nothing new."
  exit 0
fi

answer=""
while IFS= read -r line; do
  line="${line#"${line%%[![:space:]]*}"}"
  line="${line#- }"
  line="${line#\`}"
  case "$line" in
  Consumer-Impact:*)
    answer="${line#Consumer-Impact:}"
    answer="${answer%\`}"
    answer="${answer#"${answer%%[![:space:]]*}"}"
    answer="${answer%"${answer##*[![:space:]]}"}"
    [ -n "$answer" ] && break
    ;;
  esac
done <<<"$body"

if [ -n "$answer" ]; then
  echo "Consumer-Impact: $answer (${#changed[@]} package or runner files changed)."
  exit 0
fi

echo "::error::This pull request changes what consumer repositories receive, and its description has no Consumer-Impact line."
echo "Add one line to the description, then re-run the job:"
echo "  Consumer-Impact: #<issue>          the issue whose '## Consumer impact' section says how it is enforced, warned about and migrated"
echo "  Consumer-Impact: none: <reason>    when no consumer sees a difference (a refactor, a test, a comment)"
echo "See .agents/rules/consumer-impact.md. The files that reach consumers:"
printf '  %s\n' "${changed[@]}"
exit 1
