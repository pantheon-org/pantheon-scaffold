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

set -euo pipefail

root="${1:-.agents/skills}"
if [ ! -d "$root" ]; then
	echo "no skills folder at $root" >&2
	exit 1
fi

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
		failed=$((failed + 1))
		continue
		;;
	esac

	if ! report="$(pantheon-skill-auditor evaluate "$path" --json)"; then
		echo "::error title=Skill $name::evaluate could not grade the skill"
		failed=$((failed + 1))
		continue
	fi
	grade="$(printf '%s' "$report" | jq -r '.grade // "?"')"
	case "$grade" in
	A | A+) echo "$name: $grade" ;;
	B | B+)
		echo "::warning title=Skill $name::grade $grade is below A"
		echo "$name: $grade (below A)"
		;;
	*)
		echo "::error title=Skill $name::grade $grade is below B (docs/agent-skills.md)"
		failed=$((failed + 1))
		;;
	esac
done

if [ "$found" -eq 0 ]; then
	echo "no skill found under $root" >&2
	exit 1
fi
if [ "$failed" -gt 0 ]; then
	echo "audit-skills: $failed of $found skill(s) below the bar"
	exit 1
fi
echo "audit-skills: $found skill(s) validated, none below B"
