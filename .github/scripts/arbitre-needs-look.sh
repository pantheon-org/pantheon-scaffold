#!/usr/bin/env bash
#
# arbitre-needs-look.sh <annotations>
#
# Says whether arbitre reported anything on a line the pull request adds or changes, so the checks notice lists it (#858, #868). arbitre
# lints every workflow, so a finding on a line the pull request leaves alone does not count: it is on the default branch too. A finding
# with no line, or in a changed file whose diff GitHub does not return, counts for the whole file. Writes `needs_look=true` to
# $GITHUB_OUTPUT when one does.
#
# <annotations> is the output of `arbitre --format github`, one workflow command per finding.
# Env: GH_TOKEN (pull-requests: read), GH_REPO (owner/name), PR_NUMBER

set -euo pipefail

: "${GH_REPO:?}" "${PR_NUMBER:?}"
report="${1:?usage: arbitre-needs-look.sh <annotations>}"

# One finding per line: file, first line, last line (0 and 0 when arbitre names no line).
found="$(awk '/^::(warning|error) / {
  split($0, part, "::"); props = part[2]; sub(/^(warning|error) /, "", props)
  file = ""; from = 0; to = 0
  n = split(props, kv, ",")
  for (i = 1; i <= n; i++) {
    value = substr(kv[i], index(kv[i], "=") + 1)
    if (kv[i] ~ /^file=/) file = value
    if (kv[i] ~ /^line=/) from = value
    if (kv[i] ~ /^endLine=/) to = value
  }
  if (file != "") print file "\t" from + 0 "\t" (to + 0 > from + 0 ? to + 0 : from + 0)
}' "$report")"
if [ -z "$found" ]; then
  echo "arbitre reported nothing."
  exit 0
fi

# The lines the pull request writes: file and line number, or `*` for a file whose diff is not returned.
changed="$(gh api --paginate "repos/$GH_REPO/pulls/$PR_NUMBER/files?per_page=100" | jq -r '.[]
  | .filename as $file
  | if .patch == null then (if .changes > 0 then "\($file)\t*" else empty end)
    else reduce (.patch | split("\n"))[] as $row ({at: 0, added: []};
        if $row | startswith("@@") then .at = ($row | capture("\\+(?<start>[0-9]+)").start | tonumber)
        elif $row | startswith("+") then .added += [.at] | .at += 1
        elif ($row | startswith("-")) or ($row | startswith("\\")) then .
        else .at += 1 end)
      | .added[] | "\($file)\t\(.)"
    end')"

hits="$(awk -F '\t' '
  NR == FNR { if ($2 == "*") whole[$1] = 1; else added[$1, $2] = 1; if ($1 != "") touched[$1] = 1; next }
  !($1 in touched) { next }
  ($1 in whole) || $2 == 0 { print $1; next }
  { for (line = $2; line <= $3; line++) if (($1, line) in added) { print $1 ":" $2; next } }
' <(printf '%s\n' "$changed") <(printf '%s\n' "$found") | sort -u)"
if [ -n "$hits" ]; then
  echo "arbitre reported findings on lines this pull request changes:"
  echo "$hits"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "needs_look=true" >> "$GITHUB_OUTPUT"; fi
else
  echo "arbitre reported findings, none on a line this pull request changes."
fi
