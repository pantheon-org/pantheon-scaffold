#!/usr/bin/env bash
#
# changed-paths.sh
#
# Writes `features`, `baseline` and `binary` to $GITHUB_OUTPUT from the diff against the base commit, so a documentation, pin or ruleset change does
# not rebuild the release binary, run the features or re-render the baseline. It is the same idea as the mutation job's diff gate.
#
# Usage: changed-paths.sh <base-sha>
# Base: the pull request's base or a push's `before`; empty or all zeros (a new branch) means every file.
# Runs in the repository root, which must be a full clone (`fetch-depth: 0`).

set -euo pipefail

base="${1:-}"
if [ -z "$base" ] || [ "$base" = 0000000000000000000000000000000000000000 ]; then
  files="$(git ls-files)"
else
  files="$(git diff --name-only "$base"...HEAD)"
fi

has() { printf '%s\n' "$files" | grep -Eq "$1"; }
emit() { echo "$1=$(has "$2" && echo true || echo false)" >> "$GITHUB_OUTPUT"; }

# A change to the pipeline itself can affect every job, so run them all and let the pipeline prove itself.
if has '^(\.github/(workflows|scripts))/'; then
  printf 'features=true\nbaseline=true\nbinary=true\npackage=true\n' >> "$GITHUB_OUTPUT"
  exit 0
fi

# The package and workflow gate: pkl modules, the renders they produce, and the fixtures the package tests read.
emit package '^(pkl/|presets/|scaffold\.pkl$|crates/scaffold-package-tests/fixtures/)'
# The features drive the rendered package and the runner: any of those can change a scenario's outcome.
emit features '^(crates/|features/|pkl/|scaffold\.pkl$|presets/|Cargo\.(toml|lock)$)'
# The baseline renders this repository, the fixtures and the matrix with the runner, so a runner, fixture or package change can move it.
emit baseline '^(pkl/|presets/|scaffold\.pkl$|crates/scaffold-(cli|core|release)/|crates/scaffold-package-tests/fixtures/|Cargo\.(toml|lock)$)'
# The release binary is Rust and cargo-dist only.
emit binary '^(crates/|Cargo\.(toml|lock)$|dist-workspace\.toml$|rust-toolchain\.toml$|\.cargo/)'
