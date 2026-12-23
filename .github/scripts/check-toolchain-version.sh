#!/usr/bin/env bash
# Fails unless every place that names the Rust toolchain agrees with
# rust-toolchain.toml, the single source of truth:
#   - .mise.toml                      rust = { version = "X.Y.Z", ... }
#     (mise.toml when the repository has not adopted the split; .mise.toml wins)
#   - .github/workflows/rust-ci.yml   rustup toolchain install / default X.Y.Z
#   - .github/workflows/testing.yml   the same two lines, when options.workflowLayout merges
#                                     the testing recipe; each of the two that exists is read,
#                                     and at least one must
#   - .github/workflows/cargo-deny.yml  the same two lines
#   - Cargo.toml                      rust-version = "X.Y" (the major.minor of X.Y.Z)
# The channel must be X.Y.Z; a two-part (1.92) or named (stable) channel fails before any comparison.
# Run it from anywhere inside the repository: bash .github/scripts/check-toolchain-version.sh
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

channel=$(sed -nE 's/^channel *= *"([^"]+)".*/\1/p' rust-toolchain.toml | head -n 1)
if [[ -z "$channel" ]]; then
  echo "error: no channel found in rust-toolchain.toml" >&2
  exit 1
fi
x_y_z='^[0-9]+\.[0-9]+\.[0-9]+$'
if [[ ! $channel =~ $x_y_z ]]; then
  echo "error: rust-toolchain.toml channel '$channel' is not an X.Y.Z version; pin one release, such as 1.92.0" >&2
  exit 1
fi

failures=0
expect() { # label, found, wanted
  if [[ "$2" != "$3" ]]; then
    echo "mismatch: $1 has '$2', rust-toolchain.toml has '$3'" >&2
    failures=$((failures + 1))
  fi
}

mise_file=.mise.toml
if [[ ! -f "$mise_file" ]]; then
  mise_file=mise.toml
fi
if [[ ! -f "$mise_file" ]]; then
  echo "error: no .mise.toml or mise.toml found" >&2
  exit 1
fi
mise=$(sed -nE 's/^rust *=.*version *= *"([^"]+)".*/\1/p' "$mise_file" | head -n 1)
expect "$mise_file" "$mise" "$channel"

workflows=""
for candidate in .github/workflows/rust-ci.yml .github/workflows/testing.yml; do
  if [[ -f "$candidate" ]]; then
    workflows="$workflows $candidate"
  fi
done
if [[ -z "$workflows" ]]; then
  echo "mismatch: neither .github/workflows/rust-ci.yml nor .github/workflows/testing.yml exists" >&2
  failures=$((failures + 1))
fi

for workflow in $workflows .github/workflows/cargo-deny.yml; do
  versions=$(sed -nE 's/^ *rustup (toolchain install|default) ([^ ]+).*/\2/p' "$workflow")
  if [[ -z "$versions" ]]; then
    echo "mismatch: $workflow names no toolchain version" >&2
    failures=$((failures + 1))
    continue
  fi
  while IFS= read -r version; do
    expect "$workflow" "$version" "$channel"
  done <<<"$versions"
done

msrv=$(sed -nE 's/^rust-version *= *"([^"]+)".*/\1/p' Cargo.toml | head -n 1)
expect "Cargo.toml rust-version" "$msrv" "${channel%.*}"

if ((failures > 0)); then
  echo "error: $failures toolchain version mismatch(es); change them together" >&2
  exit 1
fi
echo "ok: toolchain $channel is used everywhere (rust-version ${channel%.*})"
