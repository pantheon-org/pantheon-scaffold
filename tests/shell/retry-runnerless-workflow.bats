#!/usr/bin/env bats
#
# Checks .github/workflows/repo-retry-runnerless.yml itself rather than its script (#852): the scopes of the workflow token, which
# files the issue for a red run on main and comments on a red release pull request.

setup() {
  load test_helper
  command -v yq > /dev/null || skip "yq is not installed"
  WORKFLOW="$REPO_ROOT/.github/workflows/repo-retry-runnerless.yml"
}

@test "retry-runnerless workflow: the token can file issues and comment on a pull request" {
  [ "$(yq -o=json '.jobs.retry.permissions' "$WORKFLOW" | jq -cS .)" = '{"contents":"read","issues":"write","pull-requests":"write"}' ]
}
