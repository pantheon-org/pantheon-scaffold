#!/usr/bin/env bash
# check-pr-issue.sh
#
# Fails a pull request whose description names no issue (.agents/rules/pull-requests.md). The workflow
# pr-issue.yml runs it as a required status check, because GitHub has no ruleset rule for a linked issue.
#
# What counts: a closing keyword (`Closes`, `Fixes`, `Resolves`, any inflection, optional colon) or `Refs`/`Ref`,
# followed by `#N` or by `OWNER/REPO#N`. HTML comments are ignored, so the template's commented examples never
# count, and the pull request's own number is not an issue it can serve. Nothing is looked up: whether the
# issue exists, is open or is the right one is the reviewer's business; this gate only asks that one is named.
#
# Inputs (environment):
#   PR_NUMBER          the pull request number; a reference to it alone is not an issue it serves
#   PR_BODY            the pull request description
#   PR_AUTHOR_TYPE     the author's GitHub user type; `Bot` is exempt (dependabot, release-please, the App)
#   NO_ISSUE_NEEDED_LABEL  `true` when the pull request carries the `no-issue-needed` label
#
# Usage: check-pr-issue.sh        (reads the environment; no argument, so a `${{ }}` value never reaches the shell)
# Exit:  0 the description names an issue, or the pull request is exempt; 1 it names none; 2 a required input is missing or unusable.
set -euo pipefail

die() {
  echo "check-pr-issue: $1" >&2
  exit 2
}

[[ -n "${PR_NUMBER:-}" ]] || die "PR_NUMBER is not set"
[[ "$PR_NUMBER" =~ ^[0-9]+$ ]] || die "PR_NUMBER is not a number: $PR_NUMBER"

if [[ "${PR_AUTHOR_TYPE:-}" == "Bot" ]]; then
  echo "::notice::No issue needed: an app opened this pull request, and an app has no issue to name."
  exit 0
fi

if [[ "${NO_ISSUE_NEEDED_LABEL:-}" == "true" ]]; then
  echo "::notice::No issue needed: the pull request carries the no-issue-needed label."
  exit 0
fi

# The description without its HTML comments. The template's examples sit in a comment, and a commented example must never satisfy the gate.
# Written as an awk state machine rather than a `sed` one-liner so it also handles a comment that opens on one line and closes on a later one,
# and so that it runs the same on GNU sed and on the BSD sed of a developer's machine.
strip_html_comments() {
  awk '
    BEGIN { comment = 0 }
    {
      line = $0
      while (1) {
        if (!comment) {
          start = index(line, "<!--")
          if (start == 0) { print line; break }
          printf "%s\n", substr(line, 1, start - 1)
          line = substr(line, start + 4)
          comment = 1
        } else {
          finish = index(line, "-->")
          if (finish == 0) { break }
          line = substr(line, finish + 3)
          comment = 0
        }
      }
    }
  '
}

# A closing keyword or Refs, an optional colon, an optional OWNER/REPO prefix, then #N. `grep -o` keeps only the match, which ends in `#N`.
pattern='(clos(e|es|ed)|fix(es|ed)?|resolv(e|es|ed)|refs?)[[:space:]]*:?[[:space:]]*([[:alnum:]_.-]+/[[:alnum:]_.-]+)?#[0-9]+'

stripped="$(printf '%s\n' "${PR_BODY:-}" | strip_html_comments)"
references="$(printf '%s\n' "$stripped" | grep -Eoi "$pattern" || true)"
numbers="$(printf '%s\n' "$references" | sed -n 's/.*#\([0-9][0-9]*\)$/\1/p' | sort -un || true)"

# The pull request cannot serve itself: `Closes #312` in pull request 312 names nothing else.
others="$(printf '%s\n' "$numbers" | grep -vx "$PR_NUMBER" || true)"

if [[ -z "$others" ]]; then
  echo "::error title=No issue named::The pull request description names no issue."
  if [[ -n "$numbers" ]]; then
    echo "It names only #$PR_NUMBER, which is this pull request; a pull request cannot serve itself."
  fi
  cat >&2 <<'MESSAGE'
Add a line to the description, as its last line:
  Closes #123   when this pull request finishes the issue, so merging closes it
  Refs #123     when it is one part of the issue
A change that needs no issue takes the `no-issue-needed` label, which a maintainer adds; say in the
description why it needs none, so the decision is on the record.
MESSAGE
  exit 1
fi

echo "The description names issue(s): $(printf '%s\n' "$others" | tr '\n' ' ')"
