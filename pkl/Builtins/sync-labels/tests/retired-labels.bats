#!/usr/bin/env bats

# A rendered job must not use a label that sync-labels deletes (#1034): `gh issue create --label` fails on a missing label.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  BUILTINS="$BATS_TEST_DIRNAME/../.."
}

@test "no Builtin labels anything with a retired label" {
  local name found=""
  while IFS= read -r name; do
    case "$name" in ''|'#'*) continue ;; esac
    found+="$(grep -rnE --include='*.sh' --include='*.pkl' --exclude-dir=tests \
      "(LABEL\", \"|--label[ =]\"?|LABEL:-|labels\[\]=)${name}([\"'} )]|\$)" "$BUILTINS" || true)"
  done < "$BUILTINS/sync-labels/assets/labels.retired.txt"
  [ -z "$found" ] || { printf '%s\n' "$found"; false; }
}
