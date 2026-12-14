#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  new_repo
  BIN="$BATS_TEST_TMPDIR/bin/scaffold-release"
  mkdir -p "$(dirname "$BIN")"
  export SCAFFOLD_RELEASE_BIN="$BIN"
}

# fake <check-exit> <due-exit> [rows]: a stand-in for scaffold-release, so the suite needs no Rust build.
fake() {
  cat > "$BIN" <<EOF
#!/usr/bin/env bash
case "\$2" in
  check) echo "docs/not-doing.md is up to date (6 entries)"; exit $1 ;;
  due) [ -n '$3' ] && printf '%s\n' '$3'; exit $2 ;;
  *) echo "unexpected call: \$*" >&2; exit 99 ;;
esac
EOF
  chmod +x "$BIN"
}

@test "check-not-doing: passes when nothing is past its review date" {
  fake 0 0
  run bash "$SCRIPTS/check-not-doing.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: no not-doing entry is past its review date"
  refute_file_has "$GITHUB_STEP_SUMMARY" "past review"
}

@test "check-not-doing: warns and still passes when an entry is past its review date" {
  fake 0 1 "no-gh-project-for-the-census  review_by 2027-03-14  A GitHub Project for the consumer census work"
  run bash "$SCRIPTS/check-not-doing.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=not-doing review::no-gh-project-for-the-census"
  assert_output_has "warning: not-doing entries are past their review date"
  assert_file_has "$GITHUB_STEP_SUMMARY" "no-gh-project-for-the-census"
  assert_file_has "$GITHUB_STEP_SUMMARY" "docs/not-doing.yaml"
}

@test "check-not-doing: fails when the page is not what the YAML renders" {
  fake 1 0
  run bash "$SCRIPTS/check-not-doing.sh"
  [ "$status" -eq 1 ]
  assert_output_has "docs/not-doing.md is up to date"
}

@test "check-not-doing: fails when the record cannot be read, with the code due exited" {
  fake 0 2
  run bash "$SCRIPTS/check-not-doing.sh"
  [ "$status" -eq 2 ]
  assert_output_has "error: not-doing due exited 2"
}

@test "check-not-doing: fails when the tool has not been built, and says how" {
  rm -f "$BIN"
  run bash "$SCRIPTS/check-not-doing.sh"
  [ "$status" -eq 1 ]
  assert_output_has "cargo build -p scaffold-release --locked"
}
