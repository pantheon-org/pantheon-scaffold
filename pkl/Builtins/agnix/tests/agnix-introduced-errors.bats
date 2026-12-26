#!/usr/bin/env bats
# shellcheck disable=SC2016,SC1007

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  # This repository renders the agnix scripts into its local action (options.localActions), not into .github/scripts/.
  SCRIPTS="$REPO_ROOT/.github/actions/agnix"
  export INTRODUCED_FILE="$WORK/introduced.txt"
}

# report <file> <diagnostic>...: an agnix.json that checked 10 files and holds the given diagnostics (level|rule|file|line).
report() {
  local file="$1" d level rule path line items=()
  shift
  for d in "$@"; do
    IFS='|' read -r level rule path line <<<"$d"
    items+=("{\"level\":\"$level\",\"rule\":\"$rule\",\"file\":\"$path\",\"line\":${line:-1}}")
  done
  printf '{"files_checked":10,"diagnostics":[%s]}\n' "$(IFS=,; echo "${items[*]}")" > "$file"
}

@test "agnix-introduced-errors: fails and lists an error the base does not have" {
  report head.json "error|AS-001|docs/a.md|3"
  report base.json
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 1 ]
  assert_output_has "::error::This pull request introduces agnix error AS-001 in docs/a.md."
  [ "$(cat "$INTRODUCED_FILE")" = $'AS-001\tdocs/a.md' ]
}

@test "agnix-introduced-errors: passes when the base already has the error, even on another line" {
  report head.json "error|AS-001|docs/a.md|30" "error|AS-001|docs/a.md|31"
  report base.json "error|AS-001|docs/a.md|3"
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 0 ]
  [ ! -s "$INTRODUCED_FILE" ]
}

@test "agnix-introduced-errors: ignores warnings" {
  report head.json "warning|AS-002|docs/a.md|3"
  report base.json
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 0 ]
  [ ! -s "$INTRODUCED_FILE" ]
}

@test "agnix-introduced-errors: compares paths with and without a leading ./" {
  report head.json "error|AS-001|./docs/a.md|3"
  report base.json "error|AS-001|docs/a.md|3"
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 0 ]
}

@test "agnix-introduced-errors: the same rule in a new file is introduced" {
  report head.json "error|AS-001|docs/a.md" "error|AS-001|docs/b.md"
  report base.json "error|AS-001|docs/a.md"
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 1 ]
  [ "$(cat "$INTRODUCED_FILE")" = $'AS-001\tdocs/b.md' ]
}

@test "agnix-introduced-errors: does not fail on an unusable head or base output, and warns" {
  report head.json "error|AS-001|docs/a.md"
  echo 'not json' > base.json
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 0 ]
  assert_output_has "::warning::No usable agnix output to compare with the base branch"
  printf '{"files_checked":0,"diagnostics":[]}' > base.json
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 0 ]
  assert_output_has "::warning::"
}

@test "agnix-introduced-errors: exits 2 with a usage message when an argument is missing" {
  run bash "$SCRIPTS/agnix-introduced-errors.sh" head.json
  [ "$status" -eq 2 ]
  assert_output_has "usage: agnix-introduced-errors.sh"
}

@test "agnix-introduced-errors: writes to introduced-errors.txt when INTRODUCED_FILE is not set" {
  report head.json "error|AS-001|docs/a.md"
  report base.json
  run env -u INTRODUCED_FILE bash "$SCRIPTS/agnix-introduced-errors.sh" head.json base.json
  [ "$status" -eq 1 ]
  [ -s introduced-errors.txt ]
}
