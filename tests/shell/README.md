# Shell script tests

[bats-core](https://github.com/bats-core/bats-core) tests for the Shell scripts under `.github/scripts/`: one `<script>.bats` file per
script. A script that is a Builtin asset has its test beside the Builtin, in `pkl/Builtins/<name>/tests/`; a script that belongs to no
Builtin keeps its test in `tests/shell/`. `tests/shell/test_helper.bash` is shared by both trees. It is rendered from the `shell-scripts` Builtin, so change it in
`pkl/Builtins/shell-scripts/assets/` and render.
[ADR-0042](../../docs/adr/0042-colocate-each-builtins-tests-with-the-builtin.md) says why the tests live beside the Builtin, and [ADR-0023](../../docs/adr/0023-test-the-ci-shell-scripts-with-bats.md) why they run with bats.

Every `.sh` or `.sh.j2` asset of a Builtin needs such a test: `.github/scripts/check-builtin-asset-tests.sh` fails one that no `.bats`
file in the Builtin's `tests/` names outside a comment. A `.feature` file does not count. The `Shell tests` job and the
`builtin-asset-tests` pre-push step run it.

## Run them

```bash
mise install --locked                                      # pins bats, with the other tools
mise run test:shell                                        # the whole suite, in a few seconds
bats pkl/Builtins/release-bump/tests/release-bump.bats     # one Builtin's test file
bats tests/shell/check-links.bats                          # one script that belongs to no Builtin
bats -f 'tag that is not' tests/shell pkl/Builtins/*/tests  # the tests whose name matches
```

`mise run test:shell` runs `tests/shell` and every folder matching `pkl/Builtins/*/tests`.

The suite needs `git`, `jq`, `tar` and mikefarah `yq` v4 on the `PATH`; GitHub-hosted runners have them. Without that `yq`, the tests of
`check-inline-scripts.sh` that parse YAML are skipped and the guard test still runs. The tests of `check-links.sh` that check real links run the
`lychee` pinned in `mise.toml`, offline; without it they are skipped and the tests with a stand-in `lychee` still run.
`fnox-github-app-token-guide.bats` also needs `fnox`, `age` and `age-keygen`, which `mise install --locked` installs from the pins in
`mise.toml`; on GitHub Actions a missing one fails that file instead of skipping it.

`tests/shell/changed-paths.bats` is the test of the shared changed-path classifier (`.github/scripts/changed-paths.sh`): it builds a throwaway git repository for each category, because `pkl/Builtins/changed-paths.sh` is rendered through `baseFiles` and belongs to no single Builtin folder. `pkl/Builtins/rulesets/tests/check-rulesets.bats` also covers the warnings for a required status check whose workflow is path-filtered and for one that no job of any workflow produces, with workflows of several jobs, and the warning for a `Release hold` check that no ruleset file requires.

`tests/shell/sed-in-place.bats` tests no single script: it searches `.github/scripts/` and `pkl/Builtins/*/assets/` and fails on `sed -i` without a suffix, which works with the GNU `sed` of CI and not with the one of macOS.

`tests/shell/verify-upgrade.bats` tests the release's upgrade check (`.github/scripts/verify-upgrade.sh`) with a stand-in `mise` and `gh` and the real `git`: it covers which versions are chosen and that each failing stage stops the script, not a real upgrade ([docs/release-process.md](../../docs/release-process.md#the-upgrade-check)).

`tests/shell/tool-download.bats` tests no script file: it runs the `run:` blocks of the tool install steps of `scan-secrets.yml` and of the `agnix` action (`.github/actions/agnix/action.yml`), read from the rendered files with `yq`, with the real `curl` against a local server. It also needs `python3` for that server.

`tests/shell/bot-pr-failures-workflow.bats` tests no script file either: it reads `.github/workflows/repo-bot-pr-failures.yml` with `yq` and fails when its `workflow_run` list misses a workflow with a `pull_request` trigger, when a job holds more scopes than its part needs, when `gather` skips a cancelled run, or when the workflow or its closed trigger (`pr-bot-closed-trigger.yml`) uses `pull_request_target` ([docs/bot-pr-failures.md](../../docs/bot-pr-failures.md)). Like `tool-download.bats`, it skips when `yq` is not installed.

`tests/shell/ci-mutation-workflow.bats` reads `.github/workflows/ci-mutation.yml` with `yq`: it fails when a shard number is missing, when the shard count is written outside the matrix, or when the limit of the time warning is not the limit of the job, and it runs the warning step ([ADR-0103](../../docs/adr/0103-run-the-nightly-mutant-set-in-twelve-shards-of-at-most-90-minutes.md)). It skips without mikefarah `yq`.

`pkl/Builtins/evaluated-projects/tests/evaluated-projects.bats` runs the real `git clone` without the network: `GIT_CONFIG_KEY_0` holds a `url.<folder>.insteadOf` setting that sends `https://github.com/` to repositories the test made, and `GIT_ALLOW_PROTOCOL=file` refuses every other address.

`pkl/Builtins/sync-labels/tests/retired-labels.bats` tests no script file either: it reads the Builtins' Pkl modules and assets and fails when one of them still uses a label that `labels.retired.txt` deletes.

## A script that lives in a guide

`tests/shell/retry-runnerless-workflow.bats` reads `repo-retry-runnerless.yml` and `repo-rerun-checkbox.yml` with `yq`: the token scopes, the workflows offered an outage comment, and the condition that starts the checkbox workflow ([docs/ci-outage-retry.md](../../docs/ci-outage-retry.md)).

`pkl/Builtins/telemetry/tests/send-adoption-report.bats` runs the script from its asset folder, not from `.github/scripts/`, because this repository does not opt in to `telemetry`: it points `PANTHEON_SCAFFOLD` at a stand-in runner, and `curl` at a stub that answers the OIDC token request and records the report it is sent.

`fnox-github-app-token-guide.bats` is the one file that does not test a script under `.github/scripts/`. It tests the mise task that
`docs/guides/fnox-github-app-token.md` ships, by cutting that script out of the guide (the one fenced block whose first line is the indented
`#!/usr/bin/env bash`, with its 3 leading spaces removed) and running it with the real `fnox` and `age`; only `gh` is stubbed. A guide edit
that breaks the script, or changes it away from what the tests expect, fails the file. The task header `#MISE tools={ ... }` must name the
same `fnox` and `age` versions as `mise.toml`, so bumping either pin also means changing the header in the guide and in the task file.
Renovate does both in one pull request per tool, through the custom managers in `presets/renovate.pkl`. The
interactive prompt needs a terminal and is not tested here. Another fnox provider is stood in for by fnox's `plain` provider (clear text, so
`--allow-plain`); no real sign-in, keychain or cloud store is exercised. The file also checks that the guide still documents an existing
fnox setup (another provider, the native `github-app` lease, its permission filter and the `Resource not accessible by integration` message),
and the troubleshooting row for an age post-quantum key that an older fnox cannot read.

CI runs the suite as the `Shell tests` required check (`.github/workflows/ci-shell-tests.yml`) on every pull request and every push to `main`.
It is not part of the pre-commit hook: it takes longer than a hook should.

`validate-onboarding-report.bats` tests no script under `.github/scripts/`: it runs the validator of the `onboarding-report` skill (`.agents/skills/onboarding-report/scripts/validate-report.sh`) against the skill's own template and schema, and needs mikefarah `yq`.

`post-onboarding-report.bats` runs the other scripts of that skill (the precondition, the rendering and the posting of a report) with a stubbed `gh`.

`project-retrospective.bats` runs the scripts of the `project-retrospective` skill (`.agents/skills/project-retrospective/scripts/`) against the skill's own templates and schemas, for the full report and the release review, with a stubbed `gh` and a throwaway repository, and needs mikefarah `yq`. One test compares its schema checker with the one of `onboarding-report`: each skill carries its own copy, so a fix to one has to reach the other. The rules that only this skill has sit between the two parts that are compared.

## What a test may use

No test reaches the network or the GitHub API. `common_setup` (from `test_helper.bash`) gives each test:

- a private working directory (`$WORK`, the current directory) and `$HOME`, `GIT_CONFIG_*` pointing at nothing, and the other
  `GIT_*` variables of a git hook cleared, so a test cannot write to the repository it was started from;
- a directory of stand-in commands (`$STUBS`) in front of the `PATH`, with `gh` and `curl` already stubbed to **fail** with exit 99, so a call
  the test did not expect cannot reach the network;
- `$CALLS_LOG`, one line per stubbed call (`gh pr merge 7 --squash`), for `assert_called` and `refute_called`;
- `GH_TOKEN`, `GH_REPO`, `GITHUB_STEP_SUMMARY` and `GITHUB_OUTPUT` as the workflows set them (the last two are empty files).

`git`, `jq`, `yq`, `tar` and `base64` are the real ones, because stubbing them would test the stub. `git` runs only in a repository the test
made (`new_repo`, `commit_all`), and a push goes to a bare repository on disk, never to a URL.

| Helper | Use |
|---|---|
| `stub <name> '<body>'` | A command that logs its call and then runs the bash `<body>`, which sees `"$@"` and `$STUB_DIR` for state |
| `assert_called <text>` / `refute_called <text>` | A stubbed call contained, or did not contain, `<text>` |
| `assert_output_has <text>` | The output of the last `run` contains `<text>` |
| `assert_file_has <file> <text>` / `refute_file_has` | A file contains, or does not contain, `<text>` |
| `new_repo`, `commit_all <msg>`, `write_file <path> [text]` | A throwaway git repository and files in it |

Use `[ ... ]` or the helpers for assertions. A bare `! command` does not fail a bats test, so write `run command` and check `$status`, or
use `refute_*`.

## Add a test for a new script

1. Create `<script-name>.bats` beside the Builtin that ships the script, in `pkl/Builtins/<name>/tests/`, or in `tests/shell/` when the
   script belongs to no Builtin. Start from a small one such as `pkl/Builtins/sync-labels/tests/sync-labels.bats`:

   ```bash
   #!/usr/bin/env bats

   setup() {
     load ../../../../tests/shell/test_helper   # in a Builtin test; `load test_helper` in tests/shell/
     common_setup
     stub gh ':'            # or a body that answers by "$*", see pkl/Builtins/release-automerge/tests/release-automerge.bats; `pkl/Builtins/pr-conflict-label/tests/label-conflicts.bats` does the same for a `gh api` that answers a pull request's mergeability
   }

   @test "my-script: does the thing on the happy path" {
     run bash "$SCRIPTS/my-script.sh" arg
     [ "$status" -eq 0 ]
     assert_called "gh label create arg"
   }
   ```

2. Cover the success path and the main failure path at least: bad or missing arguments, a missing tool or file, and a non-zero exit from a
   command the script calls. Name each test `<script>: <what it does>`.

3. Give the stand-in `gh` an answer for every call the script makes, and no more. If the script needs state between calls, keep it in
   `$STUB_DIR` (see `pkl/Builtins/agnix/tests/agnix-file-issues.bats`).

4. Run `mise run lint:shell`, which the `Shell scripts` job runs in CI ([workflow-layer.md](../../docs/workflow-layer.md#the-shell-scripts-builtin)), then the suite. To see whether a test can fail, break the script on purpose (drop a flag, flip
   an exit code) and watch the test go red before you restore it.

A script that cannot be tested without changing it (a hard-coded path, a command that cannot be replaced on the `PATH`) may get the smallest
refactor that makes it testable, such as reading a path from an environment variable with the current value as the default. Say so in the
pull request. A change to what a script does is a separate pull request.

A script that is also a Builtin asset is rendered into `.github/scripts/` by this repository's own `.scaffold.pkl`, and its test lives
beside the Builtin in `pkl/Builtins/<name>/tests/`. Change its asset under `pkl/Builtins/<name>/assets/`, then render it with
`cargo run -p scaffold-cli -- render .scaffold.pkl --allow-local-package pkl`; `check` fails when the rendered copy drifts from the asset.
Templated scripts are tested through their rendered copy under `.github/scripts/`.
`pkl/Builtins/release-please/tests/tag-release.bats` is the exception: this repository has no `binary`, so it renders no `tag-release.sh`, and the test
fills in the template's two parameters itself.
