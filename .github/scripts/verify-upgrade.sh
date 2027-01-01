#!/usr/bin/env bash
#
# verify-upgrade.sh [version...]
#
# Upgrades a scratch consumer to a published release, the way a consumer does: with the runner of the version it is on,
# and not as a dry run. Run by the `verify-release` job of release.yml, after the release is published, because `upgrade`
# checks the attestation of a published release. A failure leaves the release a pre-release, which is not promoted.
#
# With no argument it starts from the highest stable release below VERSION, and from `oldest` below, and it upgrades a
# third, customised consumer from the highest stable release. An argument names another starting version for a plain
# consumer, for a run by hand (docs/release-process.md).
#
# For each starting version: set up a repository with that version's runner and package and commit it, run
# `upgrade VERSION` with that runner, then run `check` with the new one. Any of them not exiting 0 fails the script.
#
# The customised consumer also has a Preset, options that are not at their defaults and a Renovate config. After its
# upgrade `mise install --locked` must exit 0 too, and the Preset's change must still be in the rendered file.
#
# Env: VERSION (the release to upgrade to), REPO (owner/name), GH_TOKEN and GITHUB_TOKEN (read access, for gh and mise),
#      RUNNER_TEMP (where the repositories are made, default a temporary folder).

set -euo pipefail

: "${VERSION:?VERSION is needed}"
: "${REPO:?REPO is needed}"

# The oldest version in use whose runner can upgrade. Raise it to the next oldest pin when no repository pins it any more.
# 0.4.x is older and still pinned, but its runner cannot finish a plain `upgrade` to 0.13.0, so it is moved by hand (#1024).
oldest=0.6.1

# The pkl that `init` runs with, before the repository has a mise config that names one.
pkl=0.33.0

work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/verify-upgrade.XXXXXX")"
work="$(cd "$work" && pwd -P)"
# Rust is left out as in release.yml: mise cannot lock it, so `mise install --locked` would fail.
export MISE_DISABLE_TOOLS=rust MISE_TRUSTED_CONFIG_PATHS="$work" MISE_YES=1

fail() {
  echo "::error::$1" >&2
  exit 1
}

previous_release() {
  local tags
  tags="$(gh release list --repo "$REPO" --exclude-drafts --exclude-pre-releases --limit 100 --json tagName --jq '.[].tagName')" || return 1
  printf '%s\n%s\n' "$tags" "$VERSION" | sed 's/^v//' | sort -V | awk -v version="$VERSION" '
    $0 == version && !found { print previous; found = 1 }
    { previous = $0 }'
}

# run <stage> <command>...: runs the command, and names the consumer and the stage when it does not exit 0.
run() {
  local stage="$1" status=0
  shift
  "$@" || status=$?
  [ "$status" -eq 0 ] || fail "$consumer: $stage failed (exit $status)"
}

# expect_runner <stage> <version>: the repository runs that version of the runner.
expect_runner() {
  local got
  got="$(mise x -- pantheon-scaffold --version)" || fail "$consumer: $1 failed: the runner does not start"
  [ "$got" = "$2" ] || fail "$consumer: $1 failed: the runner is $got, not $2"
}

# at_least <version> <minimum>
at_least() {
  printf '%s\n' "$2" "$1" | sort -V -C
}

# What the Preset of the customised consumer sets, which no Builtin renders.
preset_change='timeout-minutes: 47'
preset_file=.github/workflows/ci-testing.yml

# commit <message>: commits everything, before the install, which sets up the git hooks of the scaffold: they are not what
# is tested here.
commit() {
  run setup git add --all
  run setup git -c user.name=verify-upgrade -c user.email=verify-upgrade@example.com -c commit.gpgsign=false \
    commit --quiet --message "$1"
}

# customise: gives the repository that `init` left what a real consumer has, and renders it with the old runner.
customise() {
  local config=.scaffold/config.pkl package options

  package="$(sed -n 's|^amends "\(.*\)#/Config\.pkl"$|\1|p' "$config")"
  [ -n "$package" ] || fail "$consumer: setup failed: $config does not amend a package"

  mkdir -p .scaffold/presets .github
  cat > .scaffold/presets/ci.pkl << EOF
import "$package#/Workflows.pkl"
import "$package#/Presets.pkl"

function apply(workflows: Mapping<String, Workflows.Workflow>): Mapping<String, Workflows.Workflow> =
  Presets.amendWorkflow(workflows, "testing", (w) ->
    w.amendJob("build-test", (j) -> (j) { \`timeout-minutes\` = 47 }))
EOF

  options='  releaseAutomergeCron = "17 3 * * 1"'
  # The case of a fixed fault joins here, from the first release that has the fix: `upgrade` starts with the old runner.
  # #942: `upgrade` found no Renovate config when it evaluated a config in .scaffold/.
  ! at_least "$from" 0.13.6 || options="$options"$'\n''  dependencyDashboard = true'
  # #1093: `upgrade` left `runnerVersion` at the old version.
  ! at_least "$from" 0.13.7 || options="$options"$'\n'"  runnerVersion = \"$from\""

  OPTIONS="$options" awk '
    { line = $0 }
    line == "workflows { ...Builtins.standardWorkflows(options) }" {
      print "presets { \"presets/ci.pkl\" }\n\nworkflows = ci.apply(Builtins.standardWorkflows(options))"
      edits++
      next
    }
    { print }
    line ~ /^import .*#\/Builtins\.pkl"$/ { print "import \"presets/ci.pkl\" as ci"; edits++ }
    line == "options {" { print ENVIRON["OPTIONS"]; edits++ }
    END { exit edits != 3 }' "$config" > "$config.new" || fail "$consumer: setup failed: $config is not as init writes it"
  mv "$config.new" "$config"

  # The repository's own Renovate config: `options.updater` is `auto`, so the package looks for it and renders Renovate.
  # --force, because the render replaces it. Renovate also takes the place of the dependabot.yml that `init` wrote. The
  # runner deletes only a file that git tracks, and renders with --force only over a committed tree.
  commit "Init with $from"
  echo '{}' > .github/renovate.json5
  run setup mise x "github:$REPO@$from" "pkl@$pkl" -- pantheon-scaffold render --force
  grep -qF "$preset_change" "$preset_file" || fail "$consumer: setup failed: the Preset changed nothing in $preset_file"
}

# verify_from <version> [customised]
verify_from() {
  local from="$1" kind="${2:-}" consumer folder
  consumer="$from to $VERSION"
  folder="$work/$from"
  if [ -n "$kind" ]; then
    consumer="customised consumer, $consumer"
    folder="$work/customised"
  fi

  echo "::group::Upgrade $consumer"
  mkdir "$folder"
  cd "$folder"
  run setup git init --quiet
  run setup mise x "github:$REPO@$from" "pkl@$pkl" -- pantheon-scaffold init --package-version "$from" \
    --ecosystem rust --toolchain 1.96.1 --binary --crate-name demo --skills --skill-name demo-skill --write
  [ -z "$kind" ] || customise
  run setup mise lock
  commit "Render with $from"
  run setup mise install --locked
  expect_runner setup "$from"

  run upgrade mise x -- pantheon-scaffold upgrade "$VERSION"
  expect_runner upgrade "$VERSION"
  run check mise x -- pantheon-scaffold check
  if [ -n "$kind" ]; then
    run install mise install --locked
    grep -qF "$preset_change" "$preset_file" || fail "$consumer: preset failed: $preset_file no longer has '$preset_change'"
  fi
  echo "::endgroup::"
  echo "$consumer: upgraded and checked"
}

customised=""
if [ "$#" -eq 0 ]; then
  previous="$(previous_release)"
  [ -n "$previous" ] || fail "no stable release below $VERSION to upgrade from"
  set -- "$previous"
  [ "$previous" = "$oldest" ] || set -- "$previous" "$oldest"
  customised="$previous"
fi

for version in "$@"; do
  verify_from "$version"
done

[ -z "$customised" ] || verify_from "$customised" customised
