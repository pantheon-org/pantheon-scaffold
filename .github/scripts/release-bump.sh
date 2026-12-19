#!/usr/bin/env bash
#
# release-bump.sh
#
# After a release is published, sets `version` in pkl/PklProject to the next patch,
# through a pull request that the App token opens and, once its checks are green, squash-merges.
# Without it the first pull request that changes the package would fail the build: a published version
# cannot be rebuilt with different contents. That holds even when a job after the publish failed (such
# as verifying the release), so the release run's conclusion does not decide: a published release does.
# Run by .github/workflows/release-bump.yml from the checkout of main.
# Env: GH_TOKEN (App token), GH_REPO (owner/name), TAG (the released tag), TAG_SHA (the commit the run was for),
#      RERUN_TOKEN (the workflow token, with actions write, to re-run a cancelled job once),
#      POLL_SECONDS (optional, default 30), MAX_POLLS (optional, default 60, which is 30 minutes at 30 seconds)
# The version file must hold exactly one line `version = "x.y.z"`; any other shape is refused before anything is created.
# Every early stop is announced in the step summary and as a notice or warning, never silent.

set -euo pipefail

version_file='pkl/PklProject'
poll_seconds="${POLL_SECONDS:-30}"
max_polls="${MAX_POLLS:-60}"
version_re='^[[:space:]]*version[[:space:]]*=[[:space:]]*"([0-9]+\.[0-9]+\.[0-9]+)"'
branch=""
pr_opened=0

say() { echo "$1" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }
url_path() { printf '%s' "$1" | jq -sRr @uri | sed 's/%2F/\//g'; }
# The version of a file's text on stdin: exactly one matching line, else nothing and a failure.
version_in() {
  local lines
  lines="$(grep -E "$version_re" || true)"
  [ "$(printf '%s' "$lines" | grep -c .)" -eq 1 ] || return 1
  sed -E "s/$version_re.*/\1/" <<<"$lines"
}
# A branch made by this run is deleted again when the run fails before its pull request is open.
# shellcheck disable=SC2329  # called by the EXIT trap below
cleanup() {
  if [ -n "$branch" ] && [ "$pr_opened" -eq 0 ]; then
    gh api --method DELETE "repos/$GH_REPO/git/refs/heads/$branch" > /dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

if ! [[ "$TAG" =~ ^v([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
  say "::notice::$TAG is not a plain vX.Y.Z release tag; no version bump."
  exit 0
fi
released="${TAG#v}"
next="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.$((BASH_REMATCH[3] + 1))"

# The tag must point at the commit the release run was for, so a branch that happens to be named v1.2.3 cannot start a bump.
ref_json="$(gh api "repos/$GH_REPO/git/ref/tags/$TAG")"
object_sha="$(jq -r .object.sha <<<"$ref_json")"
[ "$(jq -r .object.type <<<"$ref_json")" = tag ] && object_sha="$(gh api "repos/$GH_REPO/git/tags/$object_sha" --jq .object.sha)"
if [ "$object_sha" != "$TAG_SHA" ]; then
  echo "::error::$TAG points at $object_sha, not at $TAG_SHA, the commit of the release run. No bump." >&2
  exit 1
fi

# A run that stopped before publishing used no version; one that published did, whatever failed after it.
# The API answers 404 for a tag with no release, and for a draft, which is not public either.
if ! release_json="$(gh api "repos/$GH_REPO/releases/tags/$TAG" 2>&1)"; then
  if grep -q 'HTTP 404' <<<"$release_json"; then
    say "::notice::No published release for $TAG: the release run stopped before publishing, so $released is still free. No bump."
    exit 0
  fi
  echo "::error::Could not read the release for $TAG: $release_json. No bump." >&2
  exit 1
fi

if [ ! -f "$version_file" ]; then
  echo "::error::$version_file does not exist on main. No bump." >&2
  exit 1
fi
current="$(version_in < "$version_file")" || {
  echo "::error::$version_file must hold exactly one line version = \"x.y.z\". No bump." >&2
  exit 1
}
if [ "$current" = "$released" ]; then
  :
elif [ "$(printf '%s\n%s\n' "$current" "$released" | sort -V | tail -n 1)" = "$current" ]; then
  say "::notice::$version_file on main is already at $current, above the released $released. No bump needed."
  exit 0
else
  echo "::error::$version_file on main is at $current, below the released $released. Fix it by hand." >&2
  exit 1
fi

new_branch="chore/start-$next"
if [ -n "$(gh pr list --repo "$GH_REPO" --head "$new_branch" --state open --json number --jq '.[].number')" ]; then
  say "::notice::A pull request for $new_branch is already open. No second one."
  exit 0
fi

main_sha="$(gh api "repos/$GH_REPO/git/ref/heads/main" --jq .object.sha)"
gh api --method POST "repos/$GH_REPO/git/refs" -f ref="refs/heads/$new_branch" -f sha="$main_sha" > /dev/null
branch="$new_branch"
file_json="$(gh api "repos/$GH_REPO/contents/$(url_path "$version_file")?ref=$branch")"
blob_sha="$(jq -r .sha <<<"$file_json")"
text="$(jq -r .content <<<"$file_json" | base64 -d)"
if [ "$(version_in <<<"$text")" != "$released" ]; then
  echo "::error::$version_file on $branch does not hold $released any more. No bump." >&2
  exit 1
fi
content="$(sed -E "s/^([[:space:]]*version[[:space:]]*=[[:space:]]*)\"$released\"/\\1\"$next\"/" <<<"$text" | base64 | tr -d '\n')"
gh api --method PUT "repos/$GH_REPO/contents/$(url_path "$version_file")" -f message="chore(pkl): start $next" -f content="$content" -f sha="$blob_sha" -f branch="$branch" > /dev/null
pr_url="$(gh pr create --repo "$GH_REPO" --base main --head "$branch" --title "chore(pkl): start $next" \
  --body "Sets the version in $version_file to $next after $TAG was released and verified, so the next change does not fail the build of an already published version. Opened and merged by release-bump.yml once its checks pass.")"
pr_opened=1
say "Opened $pr_url"

# A job cancelled for a reason outside the change (a hung checkout, a lost runner) is re-run once, with the workflow's own token: each
# Actions run behind a cancelled check gets one `gh run rerun --failed`, which re-runs its failed and cancelled jobs. It waits until no
# check is pending first, so a real failure elsewhere stops the bump before anything is re-run.
rerun_links="" # the cancelled job links already re-run, one per line; gh keeps showing them until the re-run's jobs register
rerun_runs=""  # the runs already re-run, one per line

stop() {
  echo "::error::$1 It stays open for you." >&2
  exit 1
}

rerun_cancelled() {
  local link run runs="" err
  while IFS= read -r link; do
    grep -qxF -- "$link" <<<"$rerun_links" && continue
    [[ "$link" =~ /actions/runs/([0-9]+)/job/[0-9]+$ ]] || stop "A cancelled check on $pr_url is not a GitHub Actions job ($link), so it is not re-run."
    run="${BASH_REMATCH[1]}"
    grep -qxF -- "$run" <<<"$rerun_runs" && stop "A check of run $run on $pr_url was cancelled again after its re-run."
    case " $runs " in *" $run "*) ;; *) runs="$runs $run" ;; esac
    rerun_links="$rerun_links"$'\n'"$link"
  done <<<"$1"
  for run in $runs; do
    [ -n "${RERUN_TOKEN:-}" ] || stop "RERUN_TOKEN is not set, so run $run on $pr_url cannot be re-run."
    err="$(GH_TOKEN="$RERUN_TOKEN" gh run rerun "$run" --failed 2>&1)" || stop "Could not re-run run $run on $pr_url: $err."
    rerun_runs="$rerun_runs"$'\n'"$run"
    say "Re-ran the failed and cancelled jobs of run $run on $pr_url, once."
  done
}

# Wait for the checks to register and finish: at least one check, the same number on two polls in a row, none pending.
previous=-1
for _ in $(seq 1 "$max_polls"); do
  # gh exits non-zero while checks are pending or failing, and says "no checks reported" before any exists: read the output either way.
  checks="$(gh pr checks "$pr_url" --json bucket,link 2> /dev/null || true)"
  [ -n "$checks" ] || checks='[]'
  total="$(jq 'length' <<<"$checks")"
  pending="$(jq '[.[] | select(.bucket == "pending")] | length' <<<"$checks")"
  failed="$(jq '[.[] | select(.bucket == "fail")] | length' <<<"$checks")"
  cancelled="$(jq -r '.[] | select(.bucket == "cancel") | .link' <<<"$checks")"
  if [ "$failed" -gt 0 ]; then
    stop "$failed check(s) failed on $pr_url."
  fi
  if [ -n "$cancelled" ]; then
    [ "$pending" -gt 0 ] || rerun_cancelled "$cancelled"
    previous=-1
  elif [ "$total" -gt 0 ] && [ "$pending" -eq 0 ] && [ "$total" -eq "$previous" ]; then
    gh pr merge "$pr_url" --squash --delete-branch
    say "Merged $pr_url: the version in $version_file is now $next."
    exit 0
  else
    previous="$total"
  fi
  sleep "$poll_seconds"
done
stop "The checks on $pr_url did not finish within 30 minutes."
