#!/usr/bin/env bash
# check-branch-issue.sh
#
# Fails a push from a branch that does not name the issue it serves, as the `hk` pre-push hook runs it when
# `options.prIssue` is on. The branch is the only place a git hook can see the issue: a pull request does not
# exist at push time, so the workflow (pr-issue.yml) is the gate on the description and this is the gate on the
# work. Together they make the issue exist before the code does.
#
# Branch: <type>/<issue>-<slug>, for example feat/312-require-an-issue. The type list is a copy of
# .github/commit-types.txt, like the copy inside the Conventional Commit Title gate's regex; a test fails when
# the two drift.
#
# Exempt, because they are not a person's branch or have no issue to name:
#   main, master, HEAD (a detached checkout), dependabot/*, renovate/*, release-please--*
#
# Inputs (environment):
#   BRANCH  the branch to check; the current branch when unset, which is what a test sets
#
# Usage: check-branch-issue.sh
# Exit:  0 the branch names an issue, or is exempt; 1 it names none; 2 git could not say which branch this is.
set -euo pipefail

die() {
  echo "check-branch-issue: $1" >&2
  exit 2
}

if [[ -n "${BRANCH:-}" ]]; then
  branch="$BRANCH"
else
  branch="$(git rev-parse --abbrev-ref HEAD 2>/dev/null)" || die "git could not name the current branch"
fi

case "$branch" in
main | master)
  echo "check-branch-issue: $branch is a branch no pull request is opened from; nothing to check."
  exit 0
  ;;
HEAD)
  echo "check-branch-issue: detached HEAD; the pull request check is the gate for this push."
  exit 0
  ;;
dependabot/* | renovate/* | release-please--*)
  echo "check-branch-issue: $branch is a bot's branch; nothing to check."
  exit 0
  ;;
esac

pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)/[0-9]+-[A-Za-z0-9][A-Za-z0-9._-]*$'

if [[ ! "$branch" =~ $pattern ]]; then
  cat >&2 <<MESSAGE
check-branch-issue: the branch "$branch" does not name the issue it serves.

Name the branch <type>/<issue>-<slug>, for example:
  feat/312-require-an-issue

The type is the commit type the pull request title uses (build chore ci docs feat fix perf refactor revert
style test), the issue is the GitHub issue number, and the slug says what the work is. Open the issue first:
a pull request needs one, and the branch is where the hook can see it. Rename it before pushing:

  git branch --move "$branch" feat/<issue>-<slug>
MESSAGE
  exit 1
fi

echo "check-branch-issue: $branch names an issue."
