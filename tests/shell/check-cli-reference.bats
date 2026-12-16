#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  new_repo
  mkdir -p "$BATS_TEST_TMPDIR/bin" docs
  runner="$BATS_TEST_TMPDIR/bin/pantheon-scaffold"
  release="$BATS_TEST_TMPDIR/bin/scaffold-release"
  cat >"$runner" <<'EOF'
#!/usr/bin/env bash
[ "$1" = "__usage_spec__" ] || exit 9
printf 'name runner\n'
EOF
  cat >"$release" <<'EOF'
#!/usr/bin/env bash
[ "$1" = "__usage_spec__" ] || exit 9
printf 'name release\n'
EOF
  chmod +x "$runner" "$release"
  stub usage '
case "$1" in
  lint) exit "${FAKE_LINT_EXIT:-0}" ;;
  generate)
    spec="" out=""
    shift
    while [ "$#" -gt 0 ]; do
      case "$1" in
        -f) spec="$2"; shift 2 ;;
        --out-file) out="$2"; shift 2 ;;
        *) shift ;;
      esac
    done
    case "$spec" in
      *runner*) name=runner ;;
      *) name=release ;;
    esac
    { printf "# generated %s\\n" "$name"; cat "$spec"; } >"$out"
    ;;
  *) exit 2 ;;
esac
'
  export PANTHEON_SCAFFOLD_BIN="$runner"
  export SCAFFOLD_RELEASE_BIN="$release"
  stub rumdl '
if [ "${FAKE_RUMDL_EXIT:-0}" != 0 ]; then
  echo "bad markdown" >&2
  exit "${FAKE_RUMDL_EXIT:-0}"
fi
while [ "$#" -gt 0 ]; do
  case "$1" in
    -c) shift 2 ;;
    -q) shift ;;
    *) printf "<!-- formatted -->\n" >> "$1"; shift ;;
  esac
done
'
  export USAGE_BIN="$STUBS/usage"
  export RUMDL_BIN="$STUBS/rumdl"
  printf '# generated runner\nname runner\n<!-- formatted -->\n' >docs/cli-reference.md
  printf '# generated release\nname release\n<!-- formatted -->\n' >docs/release-reference.md
}

@test "check-cli-reference: passes when both pages match the generated output and the specs lint" {
  run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: the CLI reference pages match the exported specs"
  assert_called "usage lint -q"
  assert_called "rumdl fmt -q -c"
}

@test "check-cli-reference: fails and shows the diff when a page drifted" {
  printf '# stale\n' >docs/cli-reference.md
  run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "docs/cli-reference.md is not what the CLI spec generates"
  assert_output_has -- "--write"
}

@test "check-cli-reference: --write updates both pages" {
  printf '# stale\n' >docs/cli-reference.md
  printf '# stale\n' >docs/release-reference.md
  run bash "$SCRIPTS/check-cli-reference.sh" --write
  [ "$status" -eq 0 ]
  assert_output_has "ok: wrote docs/cli-reference.md and docs/release-reference.md"
  assert_file_has docs/cli-reference.md "# generated runner"
  assert_file_has docs/release-reference.md "# generated release"
}

@test "check-cli-reference: fails when usage lint reports an issue" {
  FAKE_LINT_EXIT=1 run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "usage lint failed"
}

@test "check-cli-reference: fails when a binary has not been built and says how" {
  rm "$runner"
  run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "cargo build -p scaffold-cli -p scaffold-release --locked"
}

@test "check-cli-reference: fails when the usage CLI is missing" {
  USAGE_BIN="$STUBS/missing-usage" run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mise install --locked"
}

@test "check-cli-reference: fails when rumdl is missing" {
  RUMDL_BIN="$STUBS/missing-rumdl" run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "mise install --locked"
}

@test "check-cli-reference: fails when formatting the generated pages fails" {
  FAKE_RUMDL_EXIT=1 run bash "$SCRIPTS/check-cli-reference.sh"
  [ "$status" -eq 1 ]
  assert_output_has "rumdl fmt failed on the generated CLI reference pages"
}

@test "check-cli-reference: refuses an unknown argument" {
  run bash "$SCRIPTS/check-cli-reference.sh" --nope
  [ "$status" -eq 2 ]
  assert_output_has "unknown argument --nope"
}
