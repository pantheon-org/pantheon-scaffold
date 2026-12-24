#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  new_repo
  printf 'path .github/*\nskip *.md\nmax-lines 20\nmax-files 3\n' >"$BATS_TEST_TMPDIR/policy"
  write_file .github/seeded.yml
  write_file src/lib.rs 'fn a() {}'
  commit_all base
  BASE=$(git rev-parse HEAD)
}

check() {
  commit_all change
  run bash "$SCRIPTS/check-agent-policy.sh" "$BASE" HEAD "$BATS_TEST_TMPDIR/policy"
}

# flagged <path> <line> <rule>: adding the line to the file is flagged by the rule, at line 1.
flagged() {
  write_file "$1" "$2"
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag $3 $1:1"
}

@test "check-agent-policy: an ordinary change is clean" {
  write_file src/new.rs 'fn b() {}'
  check
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "check-agent-policy: a change to a listed path is flagged" {
  write_file .github/workflows/ci.yml 'name: ci'
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag path .github/workflows/ci.yml"
}

@test "check-agent-policy: removing a listed file is flagged" {
  git rm -q .github/seeded.yml
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag path .github/seeded.yml"
}

@test "check-agent-policy: an added URL is flagged" {
  flagged src/u.rs 'let u = "https://example.com";' url
}

@test "check-agent-policy: an added process spawn is flagged" {
  flagged src/s.rs 'Command::new("sh")' spawn
}

@test "check-agent-policy: an added network call is flagged" {
  flagged src/n.rs 'TcpStream::connect(a)' network
}

@test "check-agent-policy: an added unsafe block is flagged, and unsafe_code is not" {
  write_file src/ok.rs '#![forbid(unsafe_code)]'
  check
  [ "$status" -eq 0 ]
  flagged src/x.rs 'unsafe { go() }' unsafe
  flagged src/w.sh 'curl -s x' network
}

@test "check-agent-policy: an added encoded blob is flagged" {
  flagged src/b.rs "let b = \"$(printf 'QUJD%.0s' $(seq 1 60))\";" blob
}

@test "check-agent-policy: an added secret read is flagged" {
  flagged src/e.rs 'env::var("API_TOKEN")' secret-env
}

@test "check-agent-policy: a bidirectional character is flagged, in a skipped file too" {
  flagged README.md "$(printf 'safe \xe2\x80\xae gpj.exe')" bidi
}

@test "check-agent-policy: a zero-width character is flagged" {
  flagged src/z.rs "$(printf 'let a\xe2\x80\x8bb = 1;')" bidi
}

@test "check-agent-policy: a byte order mark at the start of a file is not flagged" {
  printf '\xef\xbb\xbfname\n' >bom.txt
  check
  [ "$status" -eq 0 ]
}

@test "check-agent-policy: a skipped file is not read for the other rules" {
  write_file notes.md 'see https://example.com and unsafe code'
  check
  [ "$status" -eq 0 ]
}

@test "check-agent-policy: a removed line is not read" {
  write_file src/r.rs 'let u = "https://example.com";'
  commit_all with-url
  BASE=$(git rev-parse HEAD)
  write_file src/r.rs 'let u = "";'
  check
  [ "$status" -eq 0 ]
}

@test "check-agent-policy: a symlink is flagged" {
  ln -s /etc/passwd link
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag symlink link"
}

@test "check-agent-policy: a new executable bit is flagged" {
  chmod +x src/lib.rs
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag executable src/lib.rs"
}

@test "check-agent-policy: a binary file is flagged" {
  printf 'a\0b' >blob.bin
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag binary blob.bin"
}

@test "check-agent-policy: a submodule is flagged" {
  git update-index --add --cacheinfo "160000,$BASE,vendor"
  git commit -q -m sub
  run bash "$SCRIPTS/check-agent-policy.sh" "$BASE" HEAD "$BATS_TEST_TMPDIR/policy"
  [ "$status" -eq 1 ]
  assert_output_has "flag submodule vendor"
}

@test "check-agent-policy: more changed files than the limit is flagged" {
  for f in a b c d; do write_file "$f.txt"; done
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag max-files 4 files changed, the limit is 3"
}

@test "check-agent-policy: more changed lines than the limit is flagged" {
  seq 1 21 >long.txt
  check
  [ "$status" -eq 1 ]
  assert_output_has "flag max-lines 21 lines changed, the limit is 20"
}

@test "check-agent-policy: a rule that is off flags nothing" {
  echo 'off url' >>"$BATS_TEST_TMPDIR/policy"
  write_file src/u.rs 'let u = "https://example.com";'
  check
  [ "$status" -eq 0 ]
}

@test "check-agent-policy: only what the branch changed counts" {
  git checkout -q -b topic
  write_file src/t.rs 'fn t() {}'
  commit_all topic
  git checkout -q main
  write_file .github/later.yml
  commit_all main-moved
  run bash "$SCRIPTS/check-agent-policy.sh" main topic "$BATS_TEST_TMPDIR/policy"
  [ "$status" -eq 0 ]
}

@test "check-agent-policy: a file name cannot start a workflow command" {
  write_file "$(printf '.github/a\n::error::owned')" x
  check
  [ "$status" -eq 1 ]
  refute_line=$(printf '%s\n' "$output" | grep -c '^::' || true)
  [ "$refute_line" -eq 0 ]
}

@test "check-agent-policy: warns when no listed path matches anything" {
  printf 'path nowhere/*\n' >"$BATS_TEST_TMPDIR/policy"
  write_file src/new.rs 'fn b() {}'
  check
  [ "$status" -eq 0 ]
  assert_output_has "::warning::no path in the agent policy matches any file"
}

@test "check-agent-policy: exits 3 without a policy, with an unknown key and with an unknown revision" {
  run bash "$SCRIPTS/check-agent-policy.sh" "$BASE" HEAD nowhere
  [ "$status" -eq 3 ]
  echo 'paths x' >"$BATS_TEST_TMPDIR/bad"
  run bash "$SCRIPTS/check-agent-policy.sh" "$BASE" HEAD "$BATS_TEST_TMPDIR/bad"
  [ "$status" -eq 3 ]
  run bash "$SCRIPTS/check-agent-policy.sh" deadbeef HEAD "$BATS_TEST_TMPDIR/policy"
  [ "$status" -eq 3 ]
}
