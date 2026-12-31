#!/usr/bin/env bash
# The CI half of the agent policy (docs/workflow-layer.md#the-agent-policy-builtin). It runs under `workflow_run`, from a checkout of the
# default branch, so the script and the policy are that branch's. It reads the pull request's commits as data: nothing from them is
# checked out or executed. The verdict is the `Agent Policy` commit status on the pull request's head.
#
# Environment: GH_TOKEN, REPO, and from the run that started this one HEAD_SHA, HEAD_BRANCH, HEAD_OWNER; RUN_URL for the status link.
#
# A pull request passes when an app opened it and an app wrote every commit, when the diff flags nothing, or when it carries the policy's
# label. Nothing is taken from the event: the label stays only if it was added after the head arrived, or if the pull request changes
# what it changed when the label was last accepted. Each accepted label is recorded in the status description.
set -euo pipefail

policy=${POLICY:-.scaffold/agent-policy.conf}
dir=$(dirname "$0")
context="Agent Policy"
trigger=pr-agent-policy-trigger.yml
posted=false

post() {
  gh api "repos/$REPO/statuses/$HEAD_SHA" -f state="$1" -f context="$context" -f description="${2:0:140}" \
    -f target_url="${RUN_URL:-}" >/dev/null
  posted=true
}
# A required status that is never posted only says "waiting", so say that the check broke.
on_exit() {
  local code=$?
  if [ "$code" -ne 0 ] && [ "$posted" = false ]; then post error "The check could not judge this pull request" || true; fi
}
trap on_exit EXIT

[[ "$HEAD_SHA" =~ ^[0-9a-f]{40,64}$ ]] || {
  echo "::error::HEAD_SHA is not a commit id"
  exit 1
}
pulls=$(gh api --paginate -X GET "repos/$REPO/pulls" -f state=open -f head="$HEAD_OWNER:$HEAD_BRANCH" -f per_page=100 \
  -q ".[] | select(.head.sha == \"$HEAD_SHA\") | [.number, .user.type, .base.ref, .base.sha] | @tsv")
if [ -z "$pulls" ]; then
  echo "No open pull request has this head any more; the run for the newer one judges it."
  exit 0
fi

[ -f "$policy" ] || {
  echo "::error::no policy file at $policy on the default branch"
  exit 1
}
label=$(sed -n 's/^label //p' "$policy" | tr -d '\r' | head -n 1)
label=${label:-agent-policy-approved}

fetch() {
  git -c credential.helper= -c 'credential.helper=!gh auth git-credential' fetch --quiet --no-tags origin "$@"
}
has_commit() { git rev-parse --verify --quiet "$1^{commit}" >/dev/null; }

# What the pull request changes against its base: the new mode, the new object and the path of each file.
changes() {
  local from
  from=$(git merge-base "$1" "$HEAD_SHA") || return 1
  git diff --no-renames --raw --no-abbrev "$from" "$HEAD_SHA" | awk -F'\t' '{ split($1, m, " "); print m[2], m[4], $2 }'
}

has_label() {
  grep -qxF -- "$label" < <(gh api --paginate "repos/$REPO/issues/$1/labels?per_page=100" -q '.[].name')
}
labelled_at() {
  gh api --paginate "repos/$REPO/issues/$1/events?per_page=100" -q '.[] | select(.event == "labeled") | [.label.name, .created_at] | @tsv' |
    awk -F'\t' -v label="$label" '$1 == label { at = $2 } END { print at }'
}

# The heads this branch has had in a pull request, newest first, with the time GitHub saw each event. These are GitHub's own records,
# which a commit's dates are not.
heads=$(gh api -X GET "repos/$REPO/actions/workflows/$trigger/runs" -f branch="$HEAD_BRANCH" -f event=pull_request -f per_page=100 \
  -q ".workflow_runs[] | select(.head_repository.owner.login == \"$HEAD_OWNER\") | [.head_sha, .created_at] | @tsv")
arrived=$(awk -F'\t' -v sha="$HEAD_SHA" '$1 == sha { print $2 }' <<<"$heads" | sort | head -n 1)

# The newest recorded approval of pull request $1: its digest and when it was recorded.
record() {
  local sha found
  for sha in $({ echo "$HEAD_SHA"; cut -f1 <<<"$heads"; } | awk 'NF && !seen[$0]++' | head -n 20); do
    found=$(gh api "repos/$REPO/commits/$sha/statuses?per_page=100" -q "[.[] | select(.context == \"$context\" and .creator.type == \"Bot\"
      and (.description | startswith(\"Approved #$1 \")))][0] | select(.) | [(.description | split(\" \")[2]), .created_at] | @tsv")
    if [ -n "$found" ]; then
      printf '%s\n' "$found"
      return 0
    fi
  done
}

# Every finding starts with `flag`, so a file name cannot close the block.
summary() {
  {
    printf '### Agent Policy: #%s\n\n%s\n\n~~~~text\n' "$1" "$2"
    grep '^flag ' <<<"$findings"
    printf '~~~~\n'
  } >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
}

# One status per head, shared by every pull request on it: the worst verdict wins.
state=success
description=""
rank=0
verdict() {
  if [ "$1" -ge "$rank" ]; then
    rank=$1
    state=$2
    description=$3
  fi
}

while IFS=$'\t' read -r number author base_ref base_sha; do
  if [ "$author" = Bot ]; then
    authors=$(gh api --paginate "repos/$REPO/pulls/$number/commits?per_page=100" -q '.[] | .author.type // "User"')
    if [ -n "$authors" ] && ! grep -qvx Bot <<<"$authors"; then
      echo "#$number: an app opened it and wrote all of its commits: exempt."
      verdict 0 success "Exempt: opened and written by an app"
      continue
    fi
  fi

  fetch "+refs/pull/$number/head:refs/remotes/pull/head"
  has_commit "$HEAD_SHA" || fetch "$HEAD_SHA"
  has_commit "$base_sha" || fetch "$base_sha"
  digest=$({ printf '%s\n%s\n' "$number" "$base_ref"; changes "$base_sha"; } | git hash-object --stdin | cut -c1-12)

  approved=false
  if has_label "$number"; then
    at=$(labelled_at "$number")
    recorded=$(record "$number")
    recorded_digest=$(cut -f1 <<<"$recorded")
    recorded_at=$(cut -s -f2 <<<"$recorded")
    if [ "$recorded_digest" = "$digest" ]; then
      approved=true
    elif [ -n "$at" ] && [ -n "$arrived" ] && ! [[ "$at" < "$arrived" ]] && { [ -z "$recorded_at" ] || [[ "$at" > "$recorded_at" ]]; }; then
      approved=true
    else
      gh api -X DELETE "repos/$REPO/issues/$number/labels/$label" >/dev/null
      echo "::notice::#$number: removed the $label label, which was added for an earlier diff"
    fi
  fi

  status=0
  findings=$(bash "$dir/check-agent-policy.sh" "$base_sha" "$HEAD_SHA" "$policy") || status=$?
  printf '%s\n' "$findings"
  case "$status" in
    0)
      echo "#$number: nothing flagged."
      if [ "$approved" = true ]; then
        verdict 1 success "Approved #$number $digest (nothing flagged)"
      else
        verdict 0 success "Nothing flagged"
      fi
      ;;
    1)
      if [ "$approved" = true ]; then
        echo "#$number: flagged, and approved by the $label label."
        summary "$number" "Flagged, and approved by the \`$label\` label."
        verdict 2 success "Approved #$number $digest (flagged)"
      else
        echo "::error::#$number: the diff is flagged above. Read it, then add the $label label to approve it."
        summary "$number" "Read what is flagged below, then add the \`$label\` label to approve it."
        verdict 3 failure "Flagged: read the run's summary, then add the $label label"
      fi
      ;;
    *) verdict 4 error "The check could not judge this pull request" ;;
  esac
done <<<"$pulls"

post "$state" "$description"
[ "$state" != error ]
