#!/usr/bin/env bash
# Runs the workspace tests with cargo-nextest, which stops a hung test and names it, and then the doctests, which nextest
# does not run.
#
#   bash .github/scripts/cargo-nextest.sh --workspace --locked
#
# The arguments go to both runs. CARGO_RUNNER is the command that takes the cargo subcommands, `cargo` by default.
set -euo pipefail

config=.github/nextest.toml

# The config file above replaces nextest's own location, so settings left there would be dropped without a word.
if [[ -f .config/nextest.toml ]]; then
	echo "cargo-nextest: .config/nextest.toml is not read. Move its settings into $config, keep slow-timeout, and delete it." >&2
	exit 1
fi

read -ra runner <<<"${CARGO_RUNNER:-cargo}"

status=0
"${runner[@]}" nextest run --config-file "$config" --no-tests=pass "$@" || status=$?
# 104: nextest could not list the tests of a binary.
if [[ $status -eq 104 ]]; then
	cat >&2 <<'MESSAGE'
cargo-nextest: a test binary could not list its tests. A target with `harness = false` in Cargo.toml has to answer
`--list --format terse` (https://nexte.st/docs/design/custom-test-harnesses/). cucumber, for one, does not.
Either make the harness answer it, or set `rustNextest = false` in the scaffold config and render, which runs
`cargo test` again.
MESSAGE
fi
if [[ $status -ne 0 ]]; then
	exit "$status"
fi

log=$(mktemp)
trap 'rm -f "$log"' EXIT
"${runner[@]}" test --doc "$@" 2>"$log" || status=$?
cat "$log" >&2
# cargo fails `test --doc` when no package has a library, and then there are no doctests to run.
if [[ $status -ne 0 ]] && grep -q 'no library targets found' "$log"; then
	status=0
fi
exit "$status"
