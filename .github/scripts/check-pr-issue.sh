#!/usr/bin/env bash
# check-pr-issue.sh
#
# Fails a pull request whose description names no issue (.agents/rules/pull-requests.md). The workflow
# pr-issue.yml runs it as a required status check, because GitHub has no ruleset rule for a linked issue.
#
# What counts: a closing keyword (`Closes`, `Fixes`, `Resolves`, any inflection, optional colon) or `Refs`/`Ref`,
# followed by `#N` or by `OWNER/REPO#N`. HTML comments are ignored, so the template's commented examples never
# count, and the pull request's own number is not an issue it can serve.
#
# `Refs #N` says the pull request leaves work on the issue, so it is accepted only where work can honestly remain:
# when #N is a Feature, which several pull requests finish, or when the description has a non-empty `Remaining:` line
# naming the criteria left. A Task named with `Refs` and nothing remaining is a pull request that should say `Closes`,
# or the issue stays open after its work merges. The type is read with `gh api` (at most ten lookups); a number named
# by a closing keyword too counts as closing and is not looked up. An issue with no type (a personal account, an
# organisation without a `Feature` type, a number that is a pull request) is warned about and passes, and
# `Refs OWNER/REPO#N` is skipped with a notice, because the job's token reaches only this repository.
#
# Inputs (environment):
#   PR_NUMBER          the pull request number; a reference to it alone is not an issue it serves
#   PR_BODY            the pull request description
#   PR_AUTHOR_TYPE     the author's GitHub user type; `Bot` is exempt (dependabot, release-please, the App)
#   NO_ISSUE_NEEDED_LABEL  `true` when the pull request carries the `no-issue-needed` label
#   PR_ISSUE_REFS_MODE `enforce` (the default) fails `Refs` to an issue that is not a Feature with nothing `Remaining:`;
#                      `warn` reports it as a warning and passes; `off` accepts every `Refs` and looks nothing up
#   REPO               OWNER/NAME of this repository, for the type lookup; GH_TOKEN must let `gh` read its issues
#
# Usage: check-pr-issue.sh        (reads the environment; no argument, so a `${{ }}` value never reaches the shell)
# Exit:  0 the description names an issue and every `Refs` is allowed, or the pull request is exempt; 1 it names none, a `Refs` is
#        not allowed under `enforce`, or a `Refs` names an issue that does not exist; 2 a required input is missing or unusable, or a
#        lookup failed for a reason other than a missing issue.
set -euo pipefail

die() {
  echo "check-pr-issue: $1" >&2
  exit 2
}

[[ -n "${PR_NUMBER:-}" ]] || die "PR_NUMBER is not set"
[[ "$PR_NUMBER" =~ ^[0-9]+$ ]] || die "PR_NUMBER is not a number: $PR_NUMBER"

mode="${PR_ISSUE_REFS_MODE:-enforce}"
case "$mode" in
  enforce | warn | off) ;;
  *) die "PR_ISSUE_REFS_MODE must be enforce, warn or off, not: $mode" ;;
esac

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
  Refs #123     when it is one part of a Feature, or with a line naming what is left: Remaining: <criteria>
A change that needs no issue takes the `no-issue-needed` label, which a maintainer adds; say in the
description why it needs none, so the decision is on the record.
MESSAGE
  exit 1
fi

echo "The description names issue(s): $(printf '%s\n' "$others" | tr '\n' ' ')"

[[ "$mode" != "off" ]] || exit 0

# Split the references: `Refs` to this repository's issues, `Refs` to another repository's, and the numbers a closing keyword names.
closing="" refs="" remote=""
while IFS= read -r reference; do
  [[ -n "$reference" ]] || continue
  keyword="$(printf '%s' "$reference" | sed -E 's/^([[:alpha:]]+).*/\1/' | tr '[:upper:]' '[:lower:]')"
  number="${reference##*#}"
  case "$keyword" in
    ref | refs)
      if [[ "$reference" == */* ]]; then
        remote="$remote ${reference##*[[:space:]:]}"
      else
        refs="$refs $number"
      fi
      ;;
    *) [[ "$reference" == */* ]] || closing="$closing $number" ;;
  esac
done <<<"$references"

for target in $remote; do
  echo "::notice::$target is in another repository, so its type is not checked; this job's token reads only this repository."
done

# The `Refs` numbers left to check: not this pull request, not also closed by a keyword, each once.
pending=""
for number in $(printf '%s\n' "$refs" | tr ' ' '\n' | sed '/^$/d' | sort -un); do
  [[ "$number" != "$PR_NUMBER" ]] || continue
  case " $closing " in *" $number "*) continue ;; esac
  pending="$pending $number"
done
[[ -n "$pending" ]] || exit 0

# A non-empty `Remaining:` line says what the pull request leaves, which is what `Refs` is for. The line is read from the stripped
# description, so the template's commented example never counts, and the same rule decides `backlog check`'s possibly shipped list.
if printf '%s\n' "$stripped" | grep -Eiq '^[[:space:]]*remaining:[[:space:]]*[^[:space:]]'; then
  echo "Refs accepted: the description lists the work that remains in a Remaining: line."
  exit 0
fi

[[ -n "${REPO:-}" ]] || die "REPO is not set; it names the repository whose issue types are read"
lookup_err="$(mktemp)"
trap 'rm -f "$lookup_err"' EXIT

level="error"
[[ "$mode" == "enforce" ]] || level="warning"
failed=0 looked=0
for number in $pending; do
  if [[ "$looked" -ge 10 ]]; then
    echo "::notice::#$number was not looked up: the check reads at most ten issue types."
    continue
  fi
  looked=$((looked + 1))
  set +e
  # `-q` is gh's own jq filter, so the job needs no jq install.
  type="$(gh api "repos/$REPO/issues/$number" -q '.type.name // ""' 2>"$lookup_err")"
  status=$?
  set -e
  if [[ "$status" -ne 0 ]]; then
    if grep -Eq "HTTP (404|410)" "$lookup_err"; then
      echo "::error title=No such issue::Refs #$number: issue #$number does not exist in $REPO."
      failed=1
      continue
    fi
    cat "$lookup_err" >&2
    die "could not read issue #$number from $REPO"
  fi
  case "$type" in
    Feature) ;;
    "")
      echo "::warning title=Issue type unknown::#$number has no issue type, so Refs #$number is allowed. Say Closes #$number if this pull request finishes it, or add a Remaining: line naming what is left."
      ;;
    *)
      echo "::$level title=Refs on a $type::#$number is a $type, and Refs says this pull request leaves work on it."
      cat >&2 <<MESSAGE
Change the line to
  Closes #$number   when this pull request finishes the $type, so merging closes it
or keep Refs #$number and add a line naming the acceptance criteria left for a later pull request:
  Remaining: <the criteria still open>
Only a Feature, which several pull requests finish, takes Refs with nothing remaining.
MESSAGE
      [[ "$level" == "warning" ]] || failed=1
      ;;
  esac
done
exit "$failed"
