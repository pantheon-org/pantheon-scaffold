#!/usr/bin/env bash
# The verified dates of the hand-pinned values in pkl/Tools.pkl, in CI and locally. `tools check` fails when a date is missing,
# malformed, in the future or older than 90 days: a pinned value whose date has passed is one nobody has checked against upstream.
#
#   bash .github/scripts/check-tools-freshness.sh
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

bin=${SCAFFOLD_RELEASE_BIN:-target/debug/scaffold-release}
if [[ ! -x "$bin" ]]; then
	echo "error: $bin is not an executable; build it with: cargo build -p scaffold-release --locked" >&2
	exit 1
fi

"$bin" tools check
