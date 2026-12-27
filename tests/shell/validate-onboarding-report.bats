#!/usr/bin/env bats
# The validator of the onboarding report (.agents/skills/onboarding-report), against its own template and schema.

load test_helper

setup() {
  common_setup
  SKILL="$REPO_ROOT/.agents/skills/onboarding-report"
  VALIDATE="$SKILL/scripts/validate-report.sh"
  TEMPLATE="$SKILL/assets/templates/report.yaml"
  cp "$TEMPLATE" report.yaml
}

# edit <yq expression>: changes the copy of the template.
edit() { yq -i "$1" report.yaml; }

@test "the template validates" {
  run "$VALIDATE" report.yaml
  [ "$status" -eq 0 ]
}

@test "a missing required field fails and is named" {
  edit 'del(.verdict)'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *"verdict is missing"* ]]
}

@test "an unknown verdict fails and lists the allowed ones" {
  edit '.verdict = "maybe"'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *'.verdict must be one of'*'not-yet'* ]]
}

@test "a branch name instead of a commit fails" {
  edit '.target.commit = "main"'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *".target.commit does not match"* ]]
}

@test "a private repository fails" {
  edit '.target.private = true'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *".target.private must be false"* ]]
}

@test "a field the schema does not name fails, inside a list too" {
  edit '.porting[0].extra = "x"'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *".porting.0.extra is not a field of the report"* ]]
}

@test "every problem is listed, not only the first" {
  edit 'del(.spike) | .summary = ""'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *"spike is missing"* ]]
  [[ "$output" == *".summary is too short"* ]]
}

@test "the allowed values come from the schema" {
  cp "$SKILL/assets/schemas/report.schema.json" schema.json
  jq '.properties.verdict.enum += ["maybe"]' schema.json > other.json
  edit '.verdict = "maybe"'
  run "$VALIDATE" report.yaml other.json
  [ "$status" -eq 0 ]
}

@test "a schema keyword the validator cannot check is an error, not a pass" {
  jq '.properties.summary.maxLength = 1' "$SKILL/assets/schemas/report.schema.json" > other.json
  run "$VALIDATE" report.yaml other.json
  [ "$status" -eq 2 ]
  [[ "$output" == *"maxLength"* ]]
}

@test "a file that is not YAML fails" {
  printf 'a: [\n' > report.yaml
  run "$VALIDATE" report.yaml
  [ "$status" -eq 1 ]
  [[ "$output" == *"not valid YAML"* ]]
}

@test "no file is a usage error" {
  run "$VALIDATE"
  [ "$status" -eq 2 ]
}

@test "another yq is named instead of blaming the report" {
  stub yq 'echo "yq 3.4.3"'
  run "$VALIDATE" report.yaml
  [ "$status" -eq 2 ]
  [[ "$output" == *"not mikefarah yq v4"* ]]
}
