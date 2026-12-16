#!/usr/bin/env bash
# Fails when the generated CLI reference pages are not what the pinned usage CLI makes from the binaries' __usage_spec__ endpoint,
# or when either exported spec does not lint.
#
#   bash .github/scripts/check-cli-reference.sh
#   bash .github/scripts/check-cli-reference.sh --write
#
# --write replaces the two committed pages with the generated ones instead of failing. It still lints the specs.
#
# The generated Markdown is formatted with the pinned rumdl and the repository's .rumdl.toml before it is compared or written, so the
# pages pass the Markdown check without being excluded from it.
#
# Needs target/debug/pantheon-scaffold and target/debug/scaffold-release built, and the pinned usage CLI and rumdl on PATH or in
# USAGE_BIN and RUMDL_BIN.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"

write=0
if [[ "${1:-}" == "--write" ]]; then
  write=1
elif [[ -n "${1:-}" ]]; then
  echo "error: unknown argument $1 (expected --write or nothing)" >&2
  exit 2
fi

runner=${PANTHEON_SCAFFOLD_BIN:-target/debug/pantheon-scaffold}
release=${SCAFFOLD_RELEASE_BIN:-target/debug/scaffold-release}
usage_bin=${USAGE_BIN:-usage}
rumdl_bin=${RUMDL_BIN:-rumdl}

for bin in "$runner" "$release"; do
  if [[ ! -x "$bin" ]]; then
    echo "error: $bin is not an executable; build it with: cargo build -p scaffold-cli -p scaffold-release --locked" >&2
    exit 1
  fi
done
if ! command -v "$usage_bin" > /dev/null 2>&1; then
  echo "error: $usage_bin was not found; install the pinned tools with: mise install --locked" >&2
  exit 1
fi
if ! command -v "$rumdl_bin" > /dev/null 2>&1; then
  echo "error: $rumdl_bin was not found; install the pinned tools with: mise install --locked" >&2
  exit 1
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

"$runner" __usage_spec__ > "$tmp/runner.usage.kdl"
"$release" __usage_spec__ > "$tmp/release.usage.kdl"

for name in runner release; do
  if ! "$usage_bin" lint -q "$tmp/$name.usage.kdl"; then
    echo "error: usage lint failed for the $name spec" >&2
    exit 1
  fi
done

"$usage_bin" generate markdown -f "$tmp/runner.usage.kdl" --out-file "$tmp/cli-reference.md" > /dev/null
"$usage_bin" generate markdown -f "$tmp/release.usage.kdl" --out-file "$tmp/release-reference.md" > /dev/null
if ! "$rumdl_bin" fmt -q -c "$root/.rumdl.toml" "$tmp/cli-reference.md" "$tmp/release-reference.md" > "$tmp/rumdl.log" 2>&1; then
  cat "$tmp/rumdl.log" >&2
  echo "error: rumdl fmt failed on the generated CLI reference pages" >&2
  exit 1
fi

status=0
for pair in "cli-reference.md:docs/cli-reference.md" "release-reference.md:docs/release-reference.md"; do
  generated=${pair%%:*}
  committed=${pair##*:}
  if ((write)); then
    cp "$tmp/$generated" "$committed"
    continue
  fi
  if ! diff -u "$committed" "$tmp/$generated"; then
    echo "error: $committed is not what the CLI spec generates; regenerate the pages with: bash .github/scripts/check-cli-reference.sh --write" >&2
    status=1
  fi
done

if ((status != 0)); then
  exit 1
fi
if ((write)); then
  echo "ok: wrote docs/cli-reference.md and docs/release-reference.md"
else
  echo "ok: the CLI reference pages match the exported specs, and both specs lint"
fi
