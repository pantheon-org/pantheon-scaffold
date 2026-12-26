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

@test "retry-runnerless workflow: every workflow offered an outage comment is watched, and no release workflow is offered one" {
  offered="$(sed -n "/^workflows='/,/'\$/p" "$SCRIPTS/ci-outage.sh" | sed -e "s/^workflows='//" -e "s/'\$//")"
  watched="$(yq -r '.on.workflow_run.workflows[]' "$WORKFLOW")"
  [ -n "$offered" ]
  while IFS= read -r name; do
    grep -qxF -- "$name" <<< "$watched" || { echo "not watched: $name"; return 1; }
    [[ "$name" != Release* ]]
    grep -qlF "name: \"$name\"" "$REPO_ROOT"/.github/workflows/*.yml || grep -qlF "name: '$name'" "$REPO_ROOT"/.github/workflows/*.yml ||
      { echo "no workflow named: $name"; return 1; }
  done <<< "$offered"
}

@test "retry-runnerless workflow: the checkbox workflow answers only a person's edit of the workflow's own comment" {
  checkbox="$REPO_ROOT/.github/workflows/repo-rerun-checkbox.yml"
  condition="$(yq -r '.jobs.rerun.if' "$checkbox")"
  [[ "$condition" == *"github.event.sender.type != 'Bot'"* ]]
  [[ "$condition" == *"github.event.comment.user.login == 'github-actions[bot]'"* ]]
  [ "$(yq -r '.on.issue_comment.types | join(",")' "$checkbox")" = edited ]
}
