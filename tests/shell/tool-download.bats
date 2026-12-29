#!/usr/bin/env bats
# shellcheck disable=SC2016 # text for a file, a stub or a query, not to be expanded here
# The "Install ... (pinned digest)" steps of scan-secrets.yml and of the agnix action (#514): a transient download failure is retried, the archive is
# still checked against its digest, and a lasting failure names the HTTP status and the URL. The steps' run blocks are read from the
# rendered workflows and action and run with the real curl against a local server.

load test_helper

setup() {
  common_setup
  command -v yq >/dev/null || skip "yq is not installed"
  export RUNNER_TEMP="$WORK/runner" GITHUB_PATH="$WORK/github-path"

  mkdir -p "$WORK/archive/tool" "$WORK/runner"
  for name in betterleaks kingfisher agnix; do echo '#!/bin/sh' > "$WORK/archive/tool/$name"; done
  tar -czf "$WORK/tool.tar.gz" -C "$WORK/archive" tool
  SHA256="$(sha256sum "$WORK/tool.tar.gz" | cut -d' ' -f1)"
  export SHA256 AGNIX_SHA256="$SHA256" AGNIX_VERSION=0.0.0
}

teardown() {
  [ -z "${SERVER_PID:-}" ] || kill "$SERVER_PID" 2>/dev/null || true
}

# serve <status> <count>: the first <count> requests get <status>, the later ones the archive. Sets $URL, and counts in $WORK/requests.
serve() {
  : > "$WORK/requests"
  python3 -I - "$WORK" "$1" "$2" >/dev/null 2>&1 3>&- <<'PY' &
import http.server, os, sys

work, status, count = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
seen = 0

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        global seen
        seen += 1
        with open(os.path.join(work, "requests"), "a") as log:
            log.write(self.path + "\n")
        if seen <= count:
            self.send_error(status)
            return
        with open(os.path.join(work, "tool.tar.gz"), "rb") as archive:
            body = archive.read()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
with open(os.path.join(work, "port.tmp"), "w") as port:
    port.write(str(server.server_port))
os.rename(os.path.join(work, "port.tmp"), os.path.join(work, "port"))
server.serve_forever()
PY
  SERVER_PID=$!
  for _ in $(seq 100); do [ -f "$WORK/port" ] && break; sleep 0.1; done
  URL="http://127.0.0.1:$(cat "$WORK/port")/archive.tar.gz"
  export URL
  # agnix builds its github.com URL inside the step, so this curl sends that one request to the local server too.
  stub curl 'args=(); for a in "$@"; do case "$a" in https://github.com/*) a="$URL" ;; esac; args+=("$a"); done
    exec '"$(PATH="${PATH#"$STUBS":}" command -v curl)"' --noproxy "*" "${args[@]}"'
}

# install_step <workflow> <job>: runs the run block of that job's install step, as Actions does.
install_step() {
  JOB="$2" yq -r '.jobs[strenv(JOB)].steps[] | select(.name == "Install*") | .run' "$REPO_ROOT/.github/workflows/$1" > "$WORK/step.sh"
  run bash -e "$WORK/step.sh"
}

# install_action_step <action>: the same for the install step of a composite action.
install_action_step() {
  yq -r '.runs.steps[] | select(.name == "Install*") | .run' "$REPO_ROOT/.github/actions/$1/action.yml" > "$WORK/step.sh"
  run bash -e "$WORK/step.sh"
}

requests() { wc -l < "$WORK/requests" | tr -d ' '; }

@test "betterleaks: a transient 504 is retried and the archive is installed" {
  serve 504 2
  install_step scan-secrets.yml betterleaks
  [ "$status" -eq 0 ]
  [ "$(requests)" -eq 3 ]
  assert_file_has "$GITHUB_PATH" "$RUNNER_TEMP/betterleaks/tool"
}

@test "kingfisher: a transient 503 is retried" {
  serve 503 1
  install_step scan-secrets.yml kingfisher
  [ "$status" -eq 0 ]
  [ "$(requests)" -eq 2 ]
}

@test "agnix: a transient 502 is retried" {
  serve 502 1
  install_action_step agnix
  [ "$status" -eq 0 ]
  [ "$(requests)" -eq 2 ]
}

@test "a lasting failure stops after three retries and names the status and URL" {
  serve 504 99
  install_step scan-secrets.yml betterleaks
  [ "$status" -ne 0 ]
  [ "$(requests)" -eq 4 ]
  assert_output_has "::error::download failed with HTTP status 504: $URL"
  [ ! -s "$GITHUB_PATH" ]
}

@test "an archive that does not match the pinned digest is refused after a retry" {
  serve 504 1
  SHA256="$(printf '0%.0s' $(seq 64))"
  install_step scan-secrets.yml betterleaks
  [ "$status" -ne 0 ]
  [ "$(requests)" -eq 2 ]
  [ ! -s "$GITHUB_PATH" ]
}
