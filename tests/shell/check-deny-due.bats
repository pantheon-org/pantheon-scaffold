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

# fake <exit> [stdout] [stderr]: a stand-in for scaffold-release that answers only `deny due`, so the suite needs no Rust build.
fake() {
  cat > "$BIN" <<EOF
#!/usr/bin/env bash
[ "\$*" = "deny due" ] || { echo "unexpected call: \$*" >&2; exit 99; }
[ -n '$2' ] && printf '%s\n' '$2'
[ -n '$3' ] && printf '%s\n' '$3' >&2
exit $1
EOF
  chmod +x "$BIN"
}

@test "check-deny-due: passes and says so when nothing is due" {
  fake 0 "ok: no advisory ignore in deny.toml is due for review (2 checked)"
  run bash "$SCRIPTS/check-deny-due.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: no advisory ignore in deny.toml is due for review"
  refute_file_has "$GITHUB_STEP_SUMMARY" "due for review"
}

@test "check-deny-due: warns and still passes when an ignore is due" {
  fake 1 "RUSTSEC-2026-0543	review by 21-03-2027	chrono via worker 0.9.0, 100% unmaintained"
  run bash "$SCRIPTS/check-deny-due.sh"
  [ "$status" -eq 0 ]
  assert_output_has "warning: deny.toml advisory ignores are due for review"
  assert_output_has "::warning title=deny.toml review::RUSTSEC-2026-0543"
  assert_output_has "100%25 unmaintained"
  assert_file_has "$GITHUB_STEP_SUMMARY" "RUSTSEC-2026-0543"
  assert_file_has "$GITHUB_STEP_SUMMARY" "Review by DD-MM-YYYY"
}

@test "check-deny-due: fails with the command's message when an ignore has no review date" {
  fake 2 "" 'RUSTSEC-0000-0001: end its reason with "Review by DD-MM-YYYY"'
  run bash "$SCRIPTS/check-deny-due.sh"
  [ "$status" -eq 2 ]
  assert_output_has "error: deny due exited 2"
  assert_output_has 'RUSTSEC-0000-0001: end its reason with "Review by DD-MM-YYYY"'
}

@test "check-deny-due: fails when the tool has not been built, and says how" {
  rm -f "$BIN"
  run bash "$SCRIPTS/check-deny-due.sh"
  [ "$status" -eq 1 ]
  assert_output_has "cargo build -p scaffold-release --locked"
}
