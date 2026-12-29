#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  write_file README.md $'# x\n\n## Status\n\nThe four repositories are on the scaffold: `pantheon-adr`, `pantheon-journal` and `pantheon-skill-auditor`.\n\n## Next\n'
  export PINNED_pantheon_adr=v0.4.2 PINNED_pantheon_journal=v0.4.2 PINNED_pantheon_skill_auditor=v0.4.2
  # A stand-in gh: the release comes from RELEASE (absent with NO_RELEASE), and each repository's pinned version from
  # PINNED_<name>. A repository with no version has no scaffold.pkl.
  stub gh '
path=""
for a in "$@"; do case "$a" in repos/*) path="$a" ;; esac; done
case "$path" in
  */releases/latest)
    [ -z "${NO_RELEASE:-}" ] || exit 1
    printf "%s\n" "${RELEASE:-v0.4.2}"
    ;;
  */contents/scaffold.pkl)
    repo="${path#repos/*/}"
    repo="${repo%/contents/scaffold.pkl}"
    var="PINNED_${repo//-/_}"
    version="${!var:-}"
    [ -n "$version" ] || exit 1
    printf "amends \"package://github.com/x/y/releases/download/%s/p@x#/Config.pkl\"\n" "$version"
    ;;
  *)
    echo "unstubbed gh api: $path" >&2
    exit 99
    ;;
esac'
}

@test "check-readme-adoption: passes when every repository the README names is on the current release" {
  run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "check-readme-adoption: 3 repositories, each on v0.4.2, each with a scaffold.pkl"
  [[ "$output" != *"::warning::"* ]]
}

@test "check-readme-adoption: warns, without failing, when a repository is behind the current release" {
  PINNED_pantheon_journal=v0.4.1 run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "::warning::pantheon-journal amends v0.4.1, but the current release is v0.4.2"
  assert_output_has "3 repositories, 1 warning(s)"
}

@test "check-readme-adoption: warns when a repository the README names has no scaffold.pkl" {
  PINNED_pantheon_adr='' run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "::warning::pantheon-adr is named in README.md but its scaffold.pkl could not be read"
}

@test "check-readme-adoption: warns when the current release cannot be read, and still checks the files" {
  NO_RELEASE=1 run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "::warning::the current release of owner/pantheon-scaffold could not be read"
  assert_output_has "check-readme-adoption: 3 repositories, each with a scaffold.pkl"
}

@test "check-readme-adoption: a Status section that names no repository is a warning, not a pass" {
  write_file README.md $'# x\n\n## Status\n\nNothing to see.\n\n## Next\n'
  run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "::warning::README.md names no repository in its Status section, so there was nothing to check"
}

@test "check-readme-adoption: a scaffold.pkl that names no release is a warning" {
  write_file pins-none.pkl 'amends "package://github.com/x/y#/Config.pkl"'
  stub gh '
path=""
for a in "$@"; do case "$a" in repos/*) path="$a" ;; esac; done
case "$path" in
  */releases/latest) printf "v0.4.2\n" ;;
  *) cat pins-none.pkl ;;
esac'
  run bash "$SCRIPTS/check-readme-adoption.sh" README.md
  [ "$status" -eq 0 ]
  assert_output_has "has a scaffold.pkl that names no release it amends"
}

@test "check-readme-adoption: fails when the README is missing, because the check is misconfigured" {
  run bash "$SCRIPTS/check-readme-adoption.sh" NOPE.md
  [ "$status" -eq 1 ]
  assert_output_has "no README at NOPE.md"
}
