#!/usr/bin/env bash
# check-pr-template.sh
#
# Fails a pull request whose description does not fill in the repository's pull request template (.agents/rules/pull-requests.md). The
# workflow pr-issue.yml runs it as the second step of the required check `Pull Request Issue`, after check-pr-issue.sh.
#
# What it asks: every level-two heading of the template (`## What`, `## Why`, `## Notes` in the package's own template) is in the
# description, in the template's order, and each has something written under it. A section counts as empty when, once HTML comments are
# removed, it holds nothing but blank lines and issue lines (`Closes #12`, the template's bare `Refs #`): the template's guidance sits in
# comments and the issue line is check-pr-issue.sh's business, so neither is the evidence the section asks for. A section that still holds
# exactly the text the template wrote outside a comment is not filled in either. Extra sections and deeper headings are allowed.
#
# The headings are read from the repository's own template, not from a list in this script, so a repository that edits its template
# changes what the gate asks without editing the gate. A repository with no template, or a template with no `##` heading, has nothing to
# compare: the step passes with a warning that says how to add one.
#
# Inputs (environment):
#   PR_BODY                the pull request description
#   PR_AUTHOR_TYPE         the author's GitHub user type; `Bot` is exempt, as it is for check-pr-issue.sh
#   NO_ISSUE_NEEDED_LABEL  `true` when the pull request carries the `no-issue-needed` label; exempt, as it is for check-pr-issue.sh
#   PR_TEMPLATE            the template to read, relative to the working directory (default .github/pull_request_template.md)
#   PR_TEMPLATE_MODE       `enforce` (the default) fails on a finding; `warn` reports the same findings as warnings and passes
#
# Usage: check-pr-template.sh    (reads the environment; no argument, so a `${{ }}` value never reaches the shell)
# Exit:  0 the description fills in the template, or the pull request is exempt, or there is no template, or the mode is `warn`;
#        1 a heading is missing, out of order or empty; 2 an input is unusable.
set -euo pipefail

die() {
  echo "check-pr-template: $1" >&2
  exit 2
}

mode="${PR_TEMPLATE_MODE:-enforce}"
case "$mode" in
  enforce) level=error ;;
  warn) level=warning ;;
  *) die "PR_TEMPLATE_MODE must be enforce or warn, not: $mode" ;;
esac
template="${PR_TEMPLATE:-.github/pull_request_template.md}"

if [[ "${PR_AUTHOR_TYPE:-}" == "Bot" ]]; then
  echo "::notice::No template check: an app opened this pull request, and an app writes its own description."
  exit 0
fi

if [[ "${NO_ISSUE_NEEDED_LABEL:-}" == "true" ]]; then
  echo "::notice::No template check: the pull request carries the no-issue-needed label."
  exit 0
fi

if [[ ! -f "$template" ]]; then
  echo "::warning title=No pull request template::$template does not exist, so there are no sections to check."
  echo "Add the template (the pull-request-template Builtin renders .github/pull_request_template.md), or set PR_TEMPLATE to its path."
  exit 0
fi

# The text without carriage returns or HTML comments. A description edited in the browser arrives with CRLF line endings, and the template's
# guidance sits in comments, which must never count as a filled-in section. The same state machine as check-pr-issue.sh, so a comment that
# opens on one line and closes on a later one is removed too, and it runs the same on GNU and BSD systems.
# The checks notice that the checks-summary workflow keeps in the description is not the author's text, so it is dropped first.
strip() {
  tr -d '\r' | sed '/^<!-- checks-notice:start -->$/,/^<!-- checks-notice:end -->$/d' | awk '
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

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
strip < "$template" > "$work/template"
printf '%s\n' "${PR_BODY:-}" | strip > "$work/body"

# Reads the template, then the description, each split into its `##` sections, and prints one finding per line:
#   heading <name>            a heading of the template, in its order
#   missing <name>            the description has no such heading
#   order <name> <before>     the heading comes before one the template puts ahead of it
#   empty <name>              the section holds nothing once comments and issue lines are removed
#   placeholder <name>        the section holds exactly what the template wrote there
# Headings are compared without case and without trailing spaces or closing hashes. A level-one or level-two heading ends a section; a deeper
# one is part of it. The first of two headings with the same name is the one read.
findings="$(awk '
  function name(line) {
    sub(/^##[ \t]+/, "", line); sub(/[ \t#]+$/, "", line)
    return line
  }
  function issue_line(line,   l) {
    l = tolower(line)
    return l ~ /^(clos(e|es|ed)|fix(es|ed)?|resolv(e|es|ed)|refs?)[ \t]*:?[ \t]*([a-z0-9_.-]+\/[a-z0-9_.-]+)?#[0-9]*$/
  }
  FNR == 1 { file = (FILENAME == ARGV[1]) ? 1 : 2; current = "" }
  {
    line = $0
    sub(/^[ \t]+/, "", line); sub(/[ \t]+$/, "", line)
    if (line ~ /^##[ \t]+[^ \t]/ && line !~ /^###/) {
      heading = name(line); key = tolower(heading)
      if ((file, key) in seen) { current = ""; next }
      seen[file, key] = 1
      count[file]++
      order[file, count[file]] = key
      label[key] = (file == 1 || !(key in label)) ? heading : label[key]
      position[file, key] = count[file]
      text[file, key] = ""
      current = key
      next
    }
    if (line ~ /^#[ \t]/ || line ~ /^##[ \t]*$/) { current = ""; next }
    if (current == "" || line == "" || issue_line(line)) next
    text[file, current] = text[file, current] "\n" line
  }
  END {
    last = 0; last_key = ""
    for (i = 1; i <= count[1]; i++) {
      key = order[1, i]
      print "heading\t" label[key]
      if (!((2, key) in seen)) { print "missing\t" label[key]; continue }
      if (position[2, key] < last) print "order\t" label[key] "\t" label[last_key]
      else { last = position[2, key]; last_key = key }
      if (text[2, key] == "") print "empty\t" label[key]
      else if (text[1, key] != "" && text[2, key] == text[1, key]) print "placeholder\t" label[key]
    }
  }
' "$work/template" "$work/body")"

headings="$(printf '%s\n' "$findings" | awk -F '\t' '$1 == "heading" { print $2 }')"
if [[ -z "$headings" ]]; then
  echo "::warning title=No headings in the pull request template::$template has no level-two heading (## Name) outside a comment, so there are no sections to check."
  exit 0
fi

problems="$(printf '%s\n' "$findings" | awk -F '\t' '
  $1 == "missing" { printf "The description is missing the heading \"## %s\".\n", $2 }
  $1 == "order" { printf "The heading \"## %s\" is out of order: the template puts it before \"## %s\".\n", $2, $3 }
  $1 == "empty" { printf "The section \"## %s\" is empty: write it, the comments and the issue line do not count.\n", $2 }
  $1 == "placeholder" { printf "The section \"## %s\" still holds the template'"'"'s own text.\n", $2 }
')"

listed="$(printf '%s\n' "$headings" | awk 'NR > 1 { printf ", " } { printf "%s", $0 } END { print "" }')"

if [[ -z "$problems" ]]; then
  echo "The description fills in the template: $listed"
  exit 0
fi

while IFS= read -r problem; do
  echo "::$level title=Pull request template::$problem"
done <<< "$problems"
cat >&2 <<MESSAGE
The description must keep the template's headings, in this order, with each section written: $listed
(from $template). Edit the pull request description; the check runs again on the edit.
MESSAGE

if [[ "$mode" == "warn" ]]; then
  echo "PR_TEMPLATE_MODE is warn, so these findings do not fail the check."
  exit 0
fi
exit 1
