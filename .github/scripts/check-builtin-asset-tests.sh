#!/usr/bin/env bash
#
# check-builtin-asset-tests.sh
#
# Fails when a shell script that a Builtin ships (a .sh or .sh.j2 file under
# pkl/Builtins/<name>/assets/) is not named by a .bats file in that Builtin's tests/
# folder (#493). A comment does not count: a test has to use the name. A .sh.j2 asset
# may be named with or without its .j2.
#
# It also fails when it finds no such script, so a moved or renamed folder cannot turn
# it into a check that passes without looking at anything.
#
# Usage: check-builtin-asset-tests.sh [builtins-dir]   (default: pkl/Builtins)
# Exit:  0 every script is named, 1 one is not, 2 no script was found

set -uo pipefail

DIR="${1:-pkl/Builtins}"
total=0
missing=0

while IFS= read -r asset; do
  total=$((total + 1))
  builtin="${asset%/assets/*}"
  name="${asset##*/}"
  name="${name%.j2}"
  # The name as a whole word, so that `run.sh` is not found in `dry-run.sh`.
  pattern="(^|[^A-Za-z0-9_.-])${name//./\\.}(\\.j2)?($|[^A-Za-z0-9_-])"
  code=""
  for test_file in "$builtin"/tests/*.bats; do
    [ -f "$test_file" ] || continue
    code="${code}$(grep -v '^[[:space:]]*#' "$test_file")"$'\n'
  done
  if ! grep -Eq "$pattern" <<< "$code"; then
    echo "$asset: no .bats file in $builtin/tests/ names $name" >&2
    missing=$((missing + 1))
  fi
done < <(find "$DIR" -type f \( -name '*.sh' -o -name '*.sh.j2' \) -path '*/assets/*' 2> /dev/null | LC_ALL=C sort)

if [ "$total" -eq 0 ]; then
  echo "check-builtin-asset-tests.sh: no .sh or .sh.j2 file under $DIR/*/assets/" >&2
  exit 2
fi
if [ "$missing" -gt 0 ]; then
  echo "$missing of $total Builtin script(s) have no bats test. Add one in the Builtin's tests/ folder (tests/shell/README.md)." >&2
  exit 1
fi
echo "All $total Builtin scripts are named by a bats test."
