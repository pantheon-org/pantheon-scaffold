#!/usr/bin/env bats
# shellcheck disable=SC2016,SC2030,SC2031

# check-pr-template.sh decides whether a pull request description fills in the repository's own pull request template: every `##`
# heading of the template, in its order, each with something written under it. The workflow pr-issue.yml runs it as a second step of
# the required check `Pull Request Issue`, so an empty description fails the same gate as one that names no issue.

setup() {
  load ../../../../tests/shell/test_helper
  common_setup
  mkdir -p .github
  cp "$REPO_ROOT/.github/pull_request_template.md" .github/pull_request_template.md
}

# body <text>: set PR_BODY to its one argument, which may hold newlines.
body() { export PR_BODY="$1"; }

good_body() {
  body "## What

Adds a check.

## Why

The gate read one line.

## Notes

Ran the bats suite.

Closes #349"
}

@test "check-pr-template: a filled-in description passes" {
  good_body
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "fills in the template: What, Why, Notes"
}

@test "check-pr-template: the checks notice does not fill in an empty section" {
  body "## What

Adds a check.

## Why

The gate read one line.

## Notes

Closes #349

<!-- checks-notice:start -->
## Checks: 1 failed
<!-- checks-notice:end -->"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has 'The section "## Notes" is empty'
}

@test "check-pr-template: Windows line endings are read like Unix ones" {
  body "$(printf '## What\r\n\r\nA change.\r\n\r\n## Why\r\n\r\nA reason.\r\n\r\n## Notes\r\n\r\nChecked.\r\n')"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
}

@test "check-pr-template: an empty description fails and names every heading" {
  body ""
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "::error title=Pull request template::"
  assert_output_has "## What"
  assert_output_has "## Why"
  assert_output_has "## Notes"
}

@test "check-pr-template: a description that is only the issue line fails" {
  body "Refs #12"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "missing the heading \"## What\""
}

@test "check-pr-template: headings out of order fail" {
  body "## Why

A reason.

## What

A change.

## Notes

Checked."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "out of order"
}

@test "check-pr-template: a Notes section holding only its comment fails" {
  body "## What

A change.

## Why

A reason.

## Notes

<!--
Evidence and caveats, for example:
- How you checked it.
-->

Closes #12"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "\"## Notes\" is empty"
  [[ "$output" != *"\"## What\" is empty"* ]]
}

@test "check-pr-template: the unchanged template fails on every section" {
  body "$(cat .github/pull_request_template.md)"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "\"## What\" is empty"
  assert_output_has "\"## Why\" is empty"
  assert_output_has "\"## Notes\" is empty"
}

@test "check-pr-template: text the template wrote outside a comment does not count as filled in" {
  printf '## What\n\nDescribe the change here.\n\n## Why\n\n## Notes\n' > .github/pull_request_template.md
  body "## What

Describe the change here.

## Why

A reason.

## Notes

Checked."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "\"## What\" still holds the template's own text"
}

@test "check-pr-template: a heading inside a comment does not count" {
  body "## What

A change.

<!--
## Why
-->

## Notes

Checked."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 1 ]
  assert_output_has "missing the heading \"## Why\""
}

@test "check-pr-template: the headings come from the repository's own template" {
  printf '## Summary\n\n<!-- what -->\n\n## Testing\n' > .github/pull_request_template.md
  body "## Summary

A change.

## Testing

Ran it."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "Summary, Testing"
}

@test "check-pr-template: PR_TEMPLATE names another template path" {
  rm .github/pull_request_template.md
  mkdir -p docs
  printf '## Change\n' > docs/pr.md
  export PR_TEMPLATE=docs/pr.md
  body "## Change

Something."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
}

@test "check-pr-template: extra sections and deeper headings are allowed" {
  good_body
  body "$PR_BODY

### Screenshots

None.

## Follow-up

Later."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
}

@test "check-pr-template: a section that holds only a deeper heading's text counts" {
  body "## What

### Part one

A change.

## Why

A reason.

## Notes

Checked."
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
}

@test "check-pr-template: warn mode reports the same findings as warnings and passes" {
  export PR_TEMPLATE_MODE=warn
  body "Refs #12"
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=Pull request template::"
  assert_output_has "missing the heading \"## What\""
  [[ "$output" != *"::error"* ]]
}

@test "check-pr-template: an unknown mode is a usage error" {
  export PR_TEMPLATE_MODE=strict
  good_body
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 2 ]
  assert_output_has "PR_TEMPLATE_MODE"
}

@test "check-pr-template: a repository with no template is warned and passes" {
  rm .github/pull_request_template.md
  body ""
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=No pull request template::"
  assert_output_has ".github/pull_request_template.md"
}

@test "check-pr-template: a template with no level-two heading is warned and passes" {
  printf 'Describe the change.\n\n<!-- ## Hidden -->\n' > .github/pull_request_template.md
  body ""
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "::warning title=No headings in the pull request template::"
}

@test "check-pr-template: an app's pull request is exempt" {
  export PR_AUTHOR_TYPE=Bot
  body ""
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "an app opened this pull request"
}

@test "check-pr-template: the no-issue-needed label exempts it, as it does the issue line" {
  export NO_ISSUE_NEEDED_LABEL=true
  body ""
  run bash "$SCRIPTS/check-pr-template.sh"
  [ "$status" -eq 0 ]
  assert_output_has "no-issue-needed"
}
