#!/usr/bin/env bash
# run-bdd-examples.sh
#
# The proof of the bdd builtin's seeds (#663, ADR-0057): renders a consumer with options.bdd for each ecosystem the builtin
# supports, from the package in this checkout, and runs the seeded example the way the consumer's bdd job does, with
# `mise run test:bdd`. The example must pass as rendered; then its expected result is changed and the run must fail, so a
# runner that passes everything cannot slip through. The `bdd examples` job of ci.yml runs it when the builtin, the mise
# builtin or Tools.pkl change, because a seed reaches a consumer once and cannot be repaired there.
#
# Only the tools the task needs are installed (node and cucumber-js for typescript); Rust comes from the PATH, so mise is told
# not to install it, as the rest of CI does.
#
# Inputs: the runner binary and the package folder (pkl/), and mise and git on the PATH; cargo too for the rust example.
#
# Usage: run-bdd-examples.sh <runner> <package-dir> [ecosystem ...]   (default: typescript rust)
# Exit:  0 every example passed as rendered and failed once broken; 1 a render failed, an example failed as rendered, or a
#        broken example passed; 2 usage.

set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "usage: run-bdd-examples.sh <runner> <package-dir> [ecosystem ...]" >&2
  exit 2
fi
runner="$1"
package="$(cd "$2" && pwd)"
shift 2
ecosystems=("$@")
if [ "${#ecosystems[@]}" -eq 0 ]; then
  ecosystems=(typescript rust)
fi

say() { echo "bdd examples: $1"; }

config_for() {
  local options='ecosystem = "typescript"'
  if [ "$1" = rust ]; then
    options='ecosystem = "rust"
  toolchain = "1.96.1"
  skills = false
  binary = false'
  fi
  cat <<EOF
amends "$package/Config.pkl"
import "$package/Builtins.pkl"

options {
  $options
  bdd = true
  runnerVersion = "0.1.9"
}

workflows { ...Builtins.standardWorkflows(options) }

files {
  ...Builtins.toolingFiles(options)
  ...Builtins.miseFiles(options)
}
EOF
}

run_task() {
  (cd "$1" && MISE_TASK_RUN_AUTO_INSTALL=false MISE_DISABLE_TOOLS=rust mise run test:bdd)
}

check_ecosystem() {
  local ecosystem="$1" repo
  repo="$(mktemp -d)"
  git -C "$repo" init -q
  config_for "$ecosystem" > "$repo/scaffold.pkl"
  if ! "$runner" render "$repo/scaffold.pkl" --root "$repo" --allow-local-package "$package" > "$repo/.render.log" 2>&1; then
    cat "$repo/.render.log" >&2
    say "$ecosystem: the render failed"
    return 1
  fi
  (cd "$repo" && mise trust -q .)
  if [ "$ecosystem" = typescript ]; then
    (cd "$repo" && mise install node npm:@cucumber/cucumber)
  fi
  if ! run_task "$repo"; then
    say "$ecosystem: the seeded example failed as rendered"
    return 1
  fi
  sed 's/Then the result is 5/Then the result is 6/' "$repo/features/example.feature" > "$repo/features/example.feature.new"
  mv "$repo/features/example.feature.new" "$repo/features/example.feature"
  if run_task "$repo" > "$repo/.broken.log" 2>&1; then
    say "$ecosystem: the example passed with a wrong expected result, so the runner checks nothing"
    return 1
  fi
  say "$ecosystem: passed as rendered, failed once broken"
}

failed=0
for ecosystem in "${ecosystems[@]}"; do
  check_ecosystem "$ecosystem" || failed=1
done
exit "$failed"
