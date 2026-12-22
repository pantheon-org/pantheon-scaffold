#!/usr/bin/env bash
# Builds, checks or tests the workspace with Mitts where it is installed, and with cargo where it is not (ADR-0061, #735).
#
#   bash .github/scripts/mitts-or-cargo.sh test --workspace --exclude scaffold-features --locked
#
# The arguments are a cargo subcommand and its flags; Mitts takes the same ones. The mise tasks build, check and test:rust
# call this script; run it through them, so the pinned tools the tests run (pkl, hk) are on the PATH rather than their shims. Mitts is pinned lazy in mise.toml, so it is installed only by `mise install --include-lazy`, and it has
# no Intel macOS build. Once any version has been installed, mise keeps a `mitts` shim on the PATH, so the shim proves
# nothing: `mise which mitts` resolves the pinned version, and only an executable it names counts as installed.
set -euo pipefail

if [[ $# -eq 0 ]]; then
	echo "usage: mitts-or-cargo.sh <cargo subcommand> [arguments...]" >&2
	exit 2
fi

mitts=""
if command -v mise >/dev/null 2>&1; then
	mitts=$(mise which mitts 2>/dev/null || true)
fi

if [[ -n "$mitts" && -x "$mitts" ]]; then
	# Mitts puts the directory of the cargo it finds first on the PATH of the tests. Where that cargo is a mise shim, every
	# tool a test runs (pkl) then goes through mise, which refuses the untrusted .mise.toml of a test's temporary project.
	# The rustup toolchain directory first keeps cargo and the tools as cargo test would find them.
	toolchain_cargo=$(rustup which cargo 2>/dev/null || true)
	if [[ -n "$toolchain_cargo" && -x "$toolchain_cargo" ]]; then
		PATH="$(dirname "$toolchain_cargo"):$PATH"
		export PATH
	fi
	echo "mitts-or-cargo: building with Mitts ($mitts)" >&2
	exec "$mitts" "$@"
fi

echo "mitts-or-cargo: Mitts is not installed, building with cargo (mise install --include-lazy installs it)" >&2
exec cargo "$@"
