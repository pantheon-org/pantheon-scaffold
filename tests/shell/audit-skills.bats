#!/usr/bin/env bats
# shellcheck disable=SC2016

setup() {
  load test_helper
  common_setup
  write_file skills/alpha/SKILL.md '# alpha'
  write_file skills/beta/SKILL.md '# beta'
  write_file skills/alpha/evals/instructions.json '{}'
}

# A stand-in auditor: `validate` answers from FAIL_VALIDATE / WARN_VALIDATE (the path it was given), and `evaluate` prints a
# grade from GRADE_ALPHA / GRADE_BETA. validate is called as `validate structure --allow-dirs=evals <path>`, so the path is $4;
# evaluate as `<path> --json`, so its path is $1.
stub_auditor() {
  stub pantheon-skill-auditor '
case "$1" in
  validate)
    [ "${FAIL_VALIDATE:-}" != "$4" ] || exit 1
    [ "${WARN_VALIDATE:-}" != "$4" ] || exit 2
    exit 0
    ;;
  evaluate)
    case "$2" in
      *alpha*) printf "{\"grade\":\"%s\"}\n" "${GRADE_ALPHA:-A}" ;;
      *beta*) printf "{\"grade\":\"%s\"}\n" "${GRADE_BETA:-B+}" ;;
      *) printf "{\"grade\":\"%s\"}\n" "${GRADE_OTHER:-A}" ;;
    esac
    ;;
esac'
}

@test "audit-skills: grades every skill and passes when none is below B" {
  stub_auditor
  run bash "$SCRIPTS/audit-skills.sh" skills
  [ "$status" -eq 0 ]
  assert_output_has "alpha: A"
  assert_output_has "beta: B+ (below A)"
  assert_output_has "audit-skills: 2 skill(s) validated, none below B"
  assert_called "./skills/alpha"
}

@test "audit-skills: fails when a grade is below B, and names the skill" {
  stub_auditor
  GRADE_BETA=C run bash "$SCRIPTS/audit-skills.sh" skills
  [ "$status" -eq 1 ]
  assert_output_has "::error title=Skill beta::grade C is below B"
  assert_output_has "audit-skills: 1 of 2 skill(s) below the bar"
}

@test "audit-skills: fails when the structure is invalid, and does not grade that skill" {
  stub_auditor
  FAIL_VALIDATE="./skills/beta/" run bash "$SCRIPTS/audit-skills.sh" skills
  [ "$status" -eq 1 ]
  assert_output_has "::error title=Skill beta::validate structure failed (exit 1)"
  assert_called "./skills/beta"
  refute_called "./skills/beta/ --json"
}

@test "audit-skills: a structure warning is reported and does not fail the run" {
  stub_auditor
  WARN_VALIDATE="./skills/alpha/" run bash "$SCRIPTS/audit-skills.sh" skills
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Skill alpha::validate structure reported warnings only"
}

@test "audit-skills: fails when there is no skills folder" {
  run bash "$SCRIPTS/audit-skills.sh" missing
  [ "$status" -eq 1 ]
  assert_output_has "no skills folder at missing"
}

@test "audit-skills: fails when the folder holds no skill" {
  rm -rf skills/alpha skills/beta
  run bash "$SCRIPTS/audit-skills.sh" skills
  [ "$status" -eq 1 ]
  assert_output_has "no skill found under skills"
}

@test "audit-skills: defaults to .agents/skills" {
  stub_auditor
  mkdir -p .agents/skills/gamma
  write_file .agents/skills/gamma/SKILL.md '# gamma'
  run bash "$SCRIPTS/audit-skills.sh"
  [ "$status" -eq 0 ]
  assert_called "./.agents/skills/gamma"
}
