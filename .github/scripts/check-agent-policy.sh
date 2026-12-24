#!/usr/bin/env bash
# Reads what a pull request's diff touches and reports it against a policy file (docs/workflow-layer.md#the-agent-policy-builtin).
#
#   check-agent-policy.sh <base> <head> <policy>
#
# The diff is <base>...<head>, so only what the branch changed counts. One line per finding, `flag <rule> <path>[:<line>]`.
# Exit 0: nothing flagged. Exit 1: flagged. Exit 3: it could not judge (bad arguments, policy or revision), which a gate treats as a fail.
#
# The policy file holds one `<key> <value>` per line; `#` starts a comment:
#   label <name>      the label that approves a flagged pull request (read by agent-policy-gate.sh)
#   path <glob>       a changed file matching it is flagged; `*` also matches `/`
#   skip <glob>       the added lines of a matching file are not read (the bidi rule still is)
#   max-lines <n>     added plus removed lines above this are flagged
#   max-files <n>     changed files above this are flagged
#   off <rule>        turns one rule off: url spawn network unsafe blob secret-env bidi symlink executable binary submodule
set -uo pipefail
export LC_ALL=C

die() {
  echo "error: $1" >&2
  exit 3
}

[ "$#" -eq 3 ] || die "usage: check-agent-policy.sh <base> <head> <policy>"
base=$1
head=$2
policy=$3
[ -f "$policy" ] || die "no policy file at $policy"
git rev-parse --verify --quiet "$base^{commit}" >/dev/null || die "unknown base revision $base"
git rev-parse --verify --quiet "$head^{commit}" >/dev/null || die "unknown head revision $head"
merge_base=$(git merge-base "$base" "$head") || die "no merge base of $base and $head"

paths=()
skips=()
off=" "
max_lines=""
max_files=""
while IFS= read -r line || [ -n "$line" ]; do
  line=${line%$'\r'}
  case "$line" in '' | '#'*) continue ;; esac
  key=${line%% *}
  value=${line#* }
  [ "$value" != "$line" ] && [ -n "$value" ] || die "policy line has no value: $line"
  case "$key" in
    label) ;;
    path) paths+=("$value") ;;
    skip) skips+=("$value") ;;
    off) off="$off$value " ;;
    max-lines | max-files)
      case "$value" in *[!0-9]*) die "$key is not a number: $value" ;; esac
      if [ "$key" = max-lines ]; then max_lines=$value; else max_files=$value; fi
      ;;
    *) die "unknown policy key: $key" ;;
  esac
done <"$policy"

# A file name comes from the pull request: keep it on one line so it cannot start a workflow command.
clean() {
  printf '%s' "$1" | tr '\000-\037\177' '?'
}

found=0
flag() {
  found=1
  echo "flag $1 $(clean "$2")"
}

enabled() {
  case "$off" in *" $1 "*) return 1 ;; esac
}

matches() {
  local file=$1 glob
  shift
  for glob in "$@"; do
    # shellcheck disable=SC2053 # the right side is a glob on purpose
    [[ $file == $glob ]] && return 0
  done
  return 1
}

# Zero-width and bidirectional control characters, as UTF-8 bytes.
bidi=$'\xe2\x80[\x8b-\x8f\xaa-\xae]|\xe2\x81[\xa0\xa6-\xa9]|\xd8\x9c|\xef\xbb\xbf'

# rule name, then the extended regular expression an added line matches.
rules=(
  url 'https?://'
  spawn 'Command::new|std::process|child_process|subprocess\.|os\.system|execSync|spawnSync|Bun\.spawn|exec\.Command'
  network 'TcpStream|UdpSocket|reqwest|ureq::|hyper::|fetch\(|XMLHttpRequest|WebSocket|urllib|requests\.(get|post)|net/http|(^|[^A-Za-z0-9_-])(curl|wget)[[:space:]]'
  unsafe '(^|[^A-Za-z0-9_])unsafe([^A-Za-z0-9_]|$)'
  blob '[A-Za-z0-9+/]{200,}'
  secret-env 'secrets\.[A-Za-z_]|(env::var|getenv|process\.env|os\.environ).*(TOKEN|SECRET|PASSWORD|_KEY)|\$\{?[A-Z0-9_]*(TOKEN|SECRET|PASSWORD)'
)

# The added lines of one file as `<line number>: <text>`. The space stands before the text, so a pattern can ask for a character before a word.
added_lines() {
  git -c core.quotePath=false diff --no-renames --no-ext-diff --no-textconv --no-color --text -U0 "$merge_base" "$head" -- ":(literal)$1" |
    awk '
      /^@@ / { split($3, at, ","); n = substr(at[1], 2) + 0; inside = 1; next }
      /^diff / { inside = 0; next }
      inside && /^\+/ { print n ": " substr($0, 2); n++ }
    '
}

report() {
  local rule=$1 path=$2 pattern=$3 lines=$4 number
  while IFS= read -r number; do
    [ -n "$number" ] && flag "$rule" "$path:$number"
  done < <(printf '%s\n' "$lines" | grep -E "^[0-9]+:.*($pattern)" | cut -d: -f1)
}

files=0
total=0
# `--raw -z`: a record of modes and object names, then the path, each ended by NUL.
while IFS= read -r -d '' meta && IFS= read -r -d '' path; do
  files=$((files + 1))
  read -r old_mode new_mode _ <<<"${meta#:}"

  if [ "${#paths[@]}" -gt 0 ] && matches "$path" "${paths[@]}"; then flag path "$path"; fi
  if printf '%s' "$path" | grep -qE "$bidi"; then enabled bidi && flag bidi "$path"; fi
  case "$new_mode" in
    120000) enabled symlink && flag symlink "$path" ;;
    160000) enabled submodule && flag submodule "$path" ;;
    100755) [ "$old_mode" != 100755 ] && enabled executable && flag executable "$path" ;;
  esac

  counts=$(git diff --no-renames --no-ext-diff --no-textconv --numstat "$merge_base" "$head" -- ":(literal)$path" | head -n 1)
  added=${counts%%$'\t'*}
  rest=${counts#*$'\t'}
  removed=${rest%%$'\t'*}
  if [ "$added" = - ]; then
    enabled binary && flag binary "$path"
    continue
  fi
  total=$((total + ${added:-0} + ${removed:-0}))
  [ "${added:-0}" -gt 0 ] && [ "$new_mode" != 160000 ] || continue

  lines=$(added_lines "$path")
  # A byte order mark at the very start of a file is ordinary.
  enabled bidi && report bidi "$path" "$bidi" "$(printf '%s\n' "$lines" | sed $'1s/^1: \xef\xbb\xbf/1: /')"
  if [ "${#skips[@]}" -gt 0 ] && matches "$path" "${skips[@]}"; then continue; fi
  i=0
  while [ "$i" -lt "${#rules[@]}" ]; do
    enabled "${rules[$i]}" && report "${rules[$i]}" "$path" "${rules[$((i + 1))]}" "$lines"
    i=$((i + 2))
  done
done < <(git diff --no-renames --no-ext-diff --raw --no-abbrev -z "$merge_base" "$head")

if [ -n "$max_files" ] && [ "$files" -gt "$max_files" ]; then flag max-files "$files files changed, the limit is $max_files"; fi
if [ -n "$max_lines" ] && [ "$total" -gt "$max_lines" ]; then flag max-lines "$total lines changed, the limit is $max_lines"; fi

# A policy whose paths name nothing here reads as coverage it does not give.
if [ "${#paths[@]}" -gt 0 ]; then
  vacuous=1
  while IFS= read -r -d '' tracked; do
    if matches "$tracked" "${paths[@]}"; then
      vacuous=0
      break
    fi
  done < <(git ls-tree -r -z --name-only "$base")
  [ "$vacuous" -eq 0 ] || echo "::warning::no path in the agent policy matches any file of the base branch"
fi

exit "$found"
