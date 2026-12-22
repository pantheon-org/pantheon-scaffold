#!/usr/bin/env bats
# shellcheck disable=SC2016

# The offline tests run the real lychee (pinned in mise.toml), because stubbing it would test the stub; they never reach the
# network. The online tests stub it, and only check what the script asks of it.

setup() {
  load test_helper
  common_setup
  new_repo
  write_file README.md $'# Title\n\n## Real heading\n\nSee [the guide](docs/guide.md#setup) and [above](#real-heading).\n'
  write_file docs/guide.md $'# Guide\n\n## Setup\n\nBack to [the readme](../README.md).\n'
  commit_all "docs: seed"
}

need_lychee() {
  command -v lychee > /dev/null 2>&1 || skip "lychee is not on the PATH (mise install --locked)"
}

@test "check-links: passes when every internal link and anchor resolves" {
  need_lychee
  run bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 0 ]
  assert_output_has "ok: every offline link in 2 Markdown files resolves"
}

@test "check-links: fails on a link to a file that does not exist" {
  need_lychee
  write_file docs/guide.md $'# Guide\n\nSee [gone](missing.md).\n'
  commit_all "docs: break a link"
  run bash "$SCRIPTS/check-links.sh" offline
  [ "$status" -eq 2 ]
  assert_output_has "missing.md"
  assert_output_has "error: broken offline links"
}

@test "check-links: fails on an anchor that no heading has" {
  need_lychee
  write_file README.md $'# Title\n\nSee [the guide](docs/guide.md#nowhere).\n'
  commit_all "docs: break an anchor"
  run bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 2 ]
  assert_output_has "guide.md#nowhere"
}

@test "check-links: leaves out CHANGELOG.md and files git does not track" {
  need_lychee
  write_file CHANGELOG.md $'[gone](missing.md)\n'
  commit_all "docs: add excluded files"
  write_file untracked.md $'[gone](missing.md)\n'
  run bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 0 ]
  assert_output_has "in 2 Markdown files"
}

@test "check-links: checks a file under archive/ like any other (ADR-0063)" {
  need_lychee
  write_file archive/old.md $'[gone](missing.md)\n'
  commit_all "docs: add a file under archive/"
  run bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 2 ]
  assert_output_has "missing.md"
}

@test "check-links: runs from a subfolder of the repository" {
  need_lychee
  cd docs
  run bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 0 ]
}

@test "check-links: online mode checks only the external links" {
  stub lychee 'exit 0'
  run bash "$SCRIPTS/check-links.sh" online
  [ "$status" -eq 0 ]
  assert_called "--scheme https --scheme http"
  assert_called "README.md docs/guide.md"
  refute_called "--offline"
}

@test "check-links: passes lychee's broken-link exit code through in online mode" {
  stub lychee 'exit 2'
  run bash "$SCRIPTS/check-links.sh" online
  [ "$status" -eq 2 ]
  assert_output_has "error: broken online links"
}

@test "check-links: reports any other lychee failure with its code" {
  stub lychee 'exit 1'
  run bash "$SCRIPTS/check-links.sh" online
  [ "$status" -eq 1 ]
  assert_output_has "error: lychee exited 1"
}

@test "check-links: rejects an unknown mode" {
  run bash "$SCRIPTS/check-links.sh" sideways
  [ "$status" -eq 1 ]
  assert_output_has "usage: check-links.sh [offline|online]"
}

@test "check-links: fails when lychee is not installed" {
  run env LYCHEE=no-such-lychee bash "$SCRIPTS/check-links.sh"
  [ "$status" -eq 1 ]
  assert_output_has "no-such-lychee is not on the PATH"
}
