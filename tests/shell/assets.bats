#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

# 11 of the scripts in .github/scripts/ are also shipped byte for byte as Builtin assets under pkl/Builtins/*/assets/. The suite tests the
# repository's own copies only, so this is what makes that cover the shipped ones: a copy that drifts from its asset fails here.

setup() {
  load test_helper
  common_setup
}

@test "assets: every Builtin asset that is also a script of this repository is byte-identical to it" {
  checked=0
  drifted=""
  for script in "$SCRIPTS"/*.sh; do
    name="$(basename "$script")"
    while IFS= read -r asset; do
      [ -n "$asset" ] || continue
      checked=$((checked + 1))
      cmp -s "$script" "$asset" || drifted+="${asset#"$REPO_ROOT"/} differs from .github/scripts/$name"$'\n'
    done < <(find "$REPO_ROOT/pkl/Builtins" -path '*/assets/*' -name "$name")
  done
  [ -z "$drifted" ] || {
    printf '%s' "$drifted" >&2
    return 1
  }
  [ "$checked" -gt 0 ]
}
