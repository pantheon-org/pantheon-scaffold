#!/bin/sh
# A `gh` that keeps the settings of one repository in files under `state/` beside it, and logs every call to `state/log`.
# No test of `settings` reaches GitHub. A file named `<METHOD>-<last part of the path>` holds an answer to give instead: the
# status on its first line, the body on its second.
state="$(dirname "$0")/state"
printf '%s\n' "$*" >> "$state/log"
if [ -f "$state/signed-out" ]; then
  echo 'To get started with GitHub CLI, please run:  gh auth login' >&2
  exit 4
fi

method=GET
path=
previous=
for word in "$@"; do
  [ "$previous" = --method ] && method=$word
  case "$word" in repos/*) path=$word ;; esac
  previous=$word
done

# As `gh api --include` prints it: the status line ends in a line feed, each header in a carriage return and a line feed, and
# an answer that is not a success exits 1 with the body still on stdout.
answer() {
  printf 'HTTP/2.0 %s\nContent-Type: application/json\r\n\r\n%s' "$1" "$2"
  case "$1" in 2*) exit 0 ;; esac
  echo "gh: HTTP $1" >&2
  exit 1
}
is() { [ "$(cat "$state/$1" 2>/dev/null)" = "$2" ]; }

slug=$(cat "$state/slug")
case "$path" in
  "repos/$slug" | "repos/$slug/"*) ;;
  *) answer '404 Not Found' '{"message":"Not Found"}' ;;
esac
canned="$state/$method-${path##*/}"
if [ -f "$canned" ]; then
  answer "$(sed -n 1p "$canned")" "$(sed -n 2p "$canned")"
fi

case "$method ${path#"repos/$slug"}" in
  'GET ')
    if [ -f "$state/lost-after-write" ] && grep -q -e '--method' "$state/log"; then
      answer '502 Bad Gateway' '{"message":"Server Error"}'
    fi
    block=
    if [ -f "$state/scanning" ]; then
      block=",\"security_and_analysis\":{\"secret_scanning\":{\"status\":\"$(cat "$state/scanning")\"},\"secret_scanning_push_protection\":{\"status\":\"$(cat "$state/push")\"}}"
    fi
    answer '200 OK' "{\"full_name\":\"$slug\",\"private\":$(cat "$state/private"),\"archived\":$(cat "$state/archived")$block}"
    ;;
  'GET /vulnerability-alerts')
    is alerts on && answer '204 No Content' ''
    answer '404 Not Found' '{"message":"Vulnerability alerts are disabled."}'
    ;;
  'GET /private-vulnerability-reporting') answer '200 OK' "{\"enabled\":$(cat "$state/reporting")}" ;;
  'PUT /vulnerability-alerts')
    [ -f "$state/later" ] && answer '202 Accepted' ''
    echo on > "$state/alerts"
    answer '204 No Content' ''
    ;;
  'PUT /private-vulnerability-reporting')
    echo true > "$state/reporting"
    answer '204 No Content' ''
    ;;
  'PATCH ')
    case "$*" in
      *'[secret_scanning][status]=enabled'*) echo enabled > "$state/scanning" ;;
      *'[secret_scanning_push_protection][status]=enabled'*) echo enabled > "$state/push" ;;
    esac
    answer '200 OK' "{\"full_name\":\"$slug\"}"
    ;;
  *) answer '404 Not Found' '{"message":"Not Found"}' ;;
esac
