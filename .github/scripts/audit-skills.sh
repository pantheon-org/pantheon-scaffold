#!/usr/bin/env bash
#
# audit-skills.sh
#
# Validates and grades every skill under .agents/skills with pantheon-skill-auditor, so a change to a skill is held to the bar
# docs/agent-skills.md sets: a structure error fails, a grade below B fails, and a grade below A says so without failing. The
# policy is the one the audit-skill Builtin gives a consumer, applied here to the shared skills.
#
# Usage: audit-skills.sh [skills dir]   (default: .agents/skills)
# Needs pantheon-skill-auditor and jq on the PATH; the workflow installs the auditor through its pinned action.
#
# AUDIT_SKIP_UNAVAILABLE=1 (the pre-push hook sets it) turns "the auditor or jq cannot run" into one message and exit 0, so a push
# is never refused for a tool that is absent or whose mise shim has no version set. A command on the PATH is not proof it runs,
# so the probe is `pantheon-skill-auditor --version`. Without the variable, an unusable tool fails as before: CI is the gate.
#
# On a pull request the workflow also sets AUDIT_BASE (the base commit) and AUDIT_COMMENT_FILE. The script then writes one Markdown
# report to that file, with a row per skill the pull request changed: its grade, its dimension scores and its eval state. It writes
# nothing when the pull request changes no skill, and the report never changes the pass and fail rules above.

set -euo pipefail

root="${1:-.agents/skills}"
if [ ! -d "$root" ]; then
	echo "no skills folder at $root" >&2
	exit 1
fi

if [ "${AUDIT_SKIP_UNAVAILABLE:-}" = "1" ]; then
	if ! jq --version >/dev/null 2>&1; then
		echo "audit-skills: jq cannot run here (missing, or a mise shim with no version set), skipping (the Audit skills job of ci.yml still grades the skills)"
		exit 0
	fi
	if ! probe="$(pantheon-skill-auditor --version 2>&1)"; then
		echo "audit-skills: pantheon-skill-auditor cannot run here, skipping (the Audit skills job of ci.yml still grades the skills). If it is a mise shim with no version set, run: mise use -g github:pantheon-org/pantheon-skill-auditor"
		echo "audit-skills: the auditor said: $(printf '%s' "$probe" | head -n 1)"
		exit 0
	fi
fi

comment="${AUDIT_COMMENT_FILE:-}"
changed=""
rows=""
if [ -n "$comment" ]; then
	rm -f "$comment"
	if [ -n "${AUDIT_BASE:-}" ]; then
		git cat-file -e "${AUDIT_BASE}^{commit}" 2>/dev/null || git fetch --quiet --depth=1 origin "$AUDIT_BASE" || true
		# The names of the skill folders the pull request touches: <root>/<name>/...
		changed="$(git diff --name-only "$AUDIT_BASE" HEAD -- "$root" 2>/dev/null | sed -E "s#^${root%/}/##" | cut -d/ -f1 | sort -u || true)"
	fi
fi

# record <name> <result> <grade> <dimensions>: one report row, only for a skill the pull request changed.
record() {
	[ -n "$comment" ] || return 0
	grep -qxF -- "$1" <<<"$changed" || return 0
	local dir="$root/$1" scenarios coverage
	scenarios="$(find "$dir/evals" -maxdepth 1 -type d -name 'scenario-*' 2>/dev/null | wc -l | tr -d ' ')"
	coverage="$(jq -r '.instructions_coverage.coverage_percentage // empty' "$dir/evals/summary.json" 2>/dev/null || true)"
	rows="${rows}| \`$1\` | $2 | $3 | $4 | ${scenarios} | ${coverage:-?}% |
"
}

failed=0
found=0
for dir in "$root"/*/; do
	[ -f "${dir}SKILL.md" ] || continue
	found=$((found + 1))
	name="$(basename "$dir")"
	# A bare relative path is read as a skill name under skills/, so give the auditor ./ or an absolute path.
	path="$dir"
	case "$path" in
	/* | ./*) ;;
	*) path="./$path" ;;
	esac

	rc=0
	pantheon-skill-auditor validate structure --allow-dirs=evals "$path" || rc=$?
	case "$rc" in
	0) ;;
	2) echo "::warning title=Skill $name::validate structure reported warnings only" ;;
	*)
		echo "::error title=Skill $name::validate structure failed (exit $rc)"
		record "$name" "fail: structure" "-" "-"
		failed=$((failed + 1))
		continue
		;;
	esac

	if ! report="$(pantheon-skill-auditor evaluate "$path" --json)"; then
		echo "::error title=Skill $name::evaluate could not grade the skill"
		record "$name" "fail: not graded" "-" "-"
		failed=$((failed + 1))
		continue
	fi
	grade="$(printf '%s' "$report" | jq -r '.grade // "?"')"
	dims="$(printf '%s' "$report" | jq -r '"\(.total // "?")/\(.maxTotal // "?"): " + ((.dimensions // {}) | to_entries | map("\(.key) \(.value)") | join(", "))')"
	case "$grade" in
	A | A+)
		echo "$name: $grade"
		record "$name" "pass" "$grade" "$dims"
		;;
	B | B+)
		echo "::warning title=Skill $name::grade $grade is below A"
		echo "$name: $grade (below A)"
		record "$name" "warn: below A" "$grade" "$dims"
		;;
	*)
		echo "::error title=Skill $name::grade $grade is below B (docs/agent-skills.md)"
		record "$name" "fail: below B" "$grade" "$dims"
		failed=$((failed + 1))
		;;
	esac
done

if [ "$found" -eq 0 ]; then
	echo "no skill found under $root" >&2
	exit 1
fi

if [ -n "$comment" ] && [ -n "$rows" ]; then
	{
		echo "<!-- skill-audit-report -->"
		echo "## Skill audit"
		echo
		# shellcheck disable=SC2016 # the backticks are Markdown code spans, not command substitutions
		echo 'The skills this pull request changes, graded by pantheon-skill-auditor. The bar is in `docs/agent-skills.md`: below B fails the `Audit skills` job, and below A warns.'
		echo
		echo "| Skill | Result | Grade | Score and dimensions | Eval scenarios | Instruction coverage |"
		echo "|---|---|---|---|---|---|"
		printf '%s' "$rows"
	} >"$comment"
	if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then cat "$comment" >>"$GITHUB_STEP_SUMMARY"; fi
fi

if [ "$failed" -gt 0 ]; then
	echo "audit-skills: $failed of $found skill(s) below the bar"
	exit 1
fi
echo "audit-skills: $found skill(s) validated, none below B"
