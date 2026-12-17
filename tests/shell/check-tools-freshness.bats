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

# fake <exit> [message]: a stand-in for scaffold-release, so the suite needs no Rust build.
fake() {
  cat > "$BIN" <<EOF
#!/usr/bin/env bash
if [ "\$*" != "tools check" ]; then
  echo "unexpected call: \$*" >&2
  exit 99
fi
[ -n '$2' ] && echo '$2' >&2
exit $1
EOF
  chmod +x "$BIN"
}

@test "check-tools-freshness: passes when every verified date is fresh" {
  fake 0
  run bash "$SCRIPTS/check-tools-freshness.sh"
  [ "$status" -eq 0 ]
}

@test "check-tools-freshness: fails when a verified date is stale" {
  fake 1 "pkl/Tools.pkl:7: const actionlint was verified on 2000-01-01, older than 90 days"
  run bash "$SCRIPTS/check-tools-freshness.sh"
  [ "$status" -eq 1 ]
  assert_output_has "const actionlint was verified on 2000-01-01"
}

@test "check-tools-freshness: fails when the tool has not been built, and says how" {
  rm -f "$BIN"
  run bash "$SCRIPTS/check-tools-freshness.sh"
  [ "$status" -eq 1 ]
  assert_output_has "cargo build -p scaffold-release --locked"
}
