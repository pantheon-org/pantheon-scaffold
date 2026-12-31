# CI failure recipes

One entry per cause, ordered by the first time this repository met it. Search by the symptom: the heading is the exact line or step name from the failing job.

## Contents

- [`.rumdl.toml was edited by hand since the last render`](#rumdltoml-was-edited-by-hand-since-the-last-render)
- [`left: N, right: 0` from pin_update_chain](#left-n-right-0-from-pin_update_chain)
- [`options.toolchain is set but options.ecosystem is "typescript"` in verify-release](#optionstoolchain-is-set-but-optionsecosystem-is-typescript-in-verify-release)
- [`'bot-conditions' audit failed` from zizmor](#bot-conditions-audit-failed-from-zizmor)
- [`.gitignore: was edited by hand since the last render`](#gitignore-was-edited-by-hand-since-the-last-render)
- [`MISSED` in Mutation tests: a mutant that no test kills](#missed-in-mutation-tests-a-mutant-that-no-test-kills)
- [`The job has exceeded the maximum execution time` in a mutation shard](#the-job-has-exceeded-the-maximum-execution-time-in-a-mutation-shard)
- [`.mise.toml not found` in verify-release](#misetoml-not-found-in-verify-release)
- [Contract schema drift: docs for function which may panic missing Panics section](#contract-schema-drift-docs-for-function-which-may-panic-missing-panics-section)
- [`docs/adr/README.md` has no row for an ADR because the index mirrors only the status word](#docsadrreadmemd-has-no-row-for-an-adr-because-the-index-mirrors-only-the-status-word)
- [`Docs drift` names `.opencode/plugins/handover/README.md: mise.toml` after an unrelated `mise.toml` change](#docs-drift-names-opencodepluginshandoverreadmemd-misetoml-after-an-unrelated-misetoml-change)
- [`could not fetch skill` fails `mise install --locked`](#could-not-fetch-skill-fails-mise-install---locked)
- [`which is neither in the new pkl/Pins.pkl nor in main's file`, green on a re-run](#which-is-neither-in-the-new-pklpinspkl-nor-in-mains-file-green-on-a-re-run)

## `.rumdl.toml was edited by hand since the last render`

- **Where:** `Scaffold check`, step "Check that the scaffold files match the render"; also the `Test` step of `Build, test, lint`, which renders and diffs.
- **Error:** `drift in 1 of 39 owned file(s):` / `.rumdl.toml: different`, or `refused 1 file(s), nothing was written: .rumdl.toml: was edited by hand since the last render (use --force to overwrite)`.
- **Cause:** `.rumdl.toml` is rendered from `pkl/Builtins/rumdl/`. Editing the file directly changes a file the scaffold owns, so `check` reports drift and the pin-update test's re-render refuses to overwrite it.
- **Fix:** change the template `pkl/Builtins/rumdl/assets/rumdl.toml.j2` (or the builtin's context) and render, or make the Markdown the linter complains about lint-clean instead of excluding it. A change that alters what every repository renders also needs the frozen baseline refreshed in the same commit.
- **Verify:** `cargo run -q -p scaffold-cli --locked -- check .scaffold.pkl --allow-local-package pkl` reports no drift; `mise x -- cargo test -p scaffold-package-tests --test pin_update_chain` passes.
- **Seen:** 04-12-2026, #213.

## `left: N, right: 0` from pin_update_chain

- **Where:** `Build, test, lint`, `Test` step, `-p scaffold-package-tests --test pin_update_chain`.
- **Error:** `a_pin_update_goes_through_the_scripts_and_gives_back_exactly_the_files_of_main` fails with `left: 3` and `right: 0`, after the same run prints `refused 1 file(s), nothing was written`.
- **Cause:** the same hand edit as above. The test runs a pin update, which renders every owned file; a rendered file whose disk copy differs from the render is refused, so the "changed files" count is not zero and the equality against `main` fails. The `refused` line above the assertion is the real error; the count is its symptom.
- **Fix:** revert the hand edit and change the builtin, as in the recipe above. Do not weaken the assertion: it is what makes a pin update provably touch only pins.
- **Verify:** rerun the same test; it passes with `right: 0` and no `refused` line.
- **Seen:** 04-12-2026, #213.

## `options.toolchain is set but options.ecosystem is "typescript"` in verify-release

- **Where:** `release`, the three `Verify the published release on …` jobs, step "Render the standard workflows and files through the package, check them, and render again". It runs only after the release is published.
- **Error:** `pkl eval failed (exit 1)` / `options.toolchain is set but options.ecosystem is "typescript": a repository that is not Rust has no Rust toolchain.`
- **Cause:** the consumer configs that `release.yml` writes with `printf` are not rendered from the package, so a breaking change to the options (here `ecosystem`, #194) does not reach them. The step that only loads the package renders nothing, so it passed with the same options.
- **Fix:** give every options block in `release.yml` the options the package now requires (`ecosystem = "rust"` beside `toolchain`). A published version stays known bad: list it in `known-bad.json` and release the next patch.
- **Verify:** `cargo test -p scaffold-package-tests --test release_workflow --locked` evaluates the standard-set options of verify-release against the package in the checkout. Before a release, run the release workflow by hand on the release branch (`docs/release-process.md`, step 3).
- **Seen:** 07-12-2026, v0.5.0, #260.

## `'bot-conditions' audit failed` from zizmor

- **Where:** `zizmor`, step "Run zizmor" (the zizmor action).
- **Error:** `'bot-conditions' audit failed on file://.github/workflows/<name>.yml` / `failed to locate subfeature ... github\.actor\s+==\s+'dependabot\[bot\]'`, and the job exits 1 with no finding listed.
- **Cause:** zizmor 1.32.0 crashes, rather than reports, on an `if:` that compares `github.actor == 'dependabot[bot]'` inside parentheses with `||`. The `!=` form in a plain `&&` chain is fine.
- **Fix:** test the pull request's author instead, `github.event.pull_request.user.login == 'dependabot[bot]'`, as the Plumber and secret-scan notice steps do. It is also the check that a bot name in `github.actor` cannot spoof. Change the Builtin and render; the frozen baseline moves in that workflow and the manifest.
- **Verify:** `zizmor --offline --min-severity high .github/workflows/<name>.yml` (pip `zizmor==1.32.0`, the version in `pkl/Tools.pkl`) reports no findings instead of the audit error.
- **Seen:** 07-12-2026, the `secrets` Builtin's first pull request.

## `.gitignore: was edited by hand since the last render`

- **Where:** `Scaffold check`, step "Check that the scaffold files match the render"; also the `Test` step of `Build, test, lint`, which renders and diffs.
- **Error:** `drift in 1 of 44 owned file(s):` / `.gitignore: different`, or `refused 1 file(s), nothing was written: .gitignore: was edited by hand since the last render (use --force to overwrite)`, with `left: 3` / `right: 0` in `pin_update_chain`.
- **Cause:** `.gitignore` in this repository is owned by the scaffold, and its extra entries come from `presets/gitignore.pkl`, the repository's own Preset amending the Builtin's file. Editing `.gitignore` directly changes a file the scaffold owns, so `check` reports drift and the re-render refuses to overwrite it.
- **Fix:** remove or add the entry in `presets/gitignore.pkl`, then render with `--force` once, because the on-disk copy has drifted: `cargo run -p scaffold-cli -- render .scaffold.pkl --allow-local-package pkl --force`. Do not touch `.gitignore` itself. The root render is one of the 61 frozen baseline configurations, so refresh the snapshot in the same commit and name it in the history in `crates/scaffold-release/baseline/README.md`; expect 1 configuration changed (the root render) in `.gitignore` and the manifest hash.
- **Verify:** `cargo run -q -p scaffold-cli --locked -- check .scaffold.pkl --allow-local-package pkl` reports `check ok: 44 owned file(s) match the render`; `cargo test -p scaffold-package-tests --test pin_update_chain --locked` passes; `scaffold-release baseline compare crates/scaffold-release/baseline/baseline.json /tmp/candidate` reports 0 differences.
- **Seen:** 07-12-2026, #275.

## `MISSED` in Mutation tests: a mutant that no test kills

- **Where:** `Mutation tests`, step "Mutation-test the changed code", or a `Mutation shard N/8` job of the nightly `mutation` workflow; the same output from a local `cargo mutants`.
- **Error:** `MISSED   crates/scaffold-release/src/backlog.rs:44:5: replace command -> i32 with 0 in 2s build + 15s test`, ending in `39 mutants tested in 5m: 13 missed, 21 caught, 5 unviable` and exit code 2.
- **Cause:** `cargo-mutants` mutates every line the diff touches, including code only a caller reaches: a dispatch arm, the exit codes, a match arm, a loader's refusals. Unit tests on the pure helpers leave those lines uncovered, and the job reports the survivor rather than the missing test. It runs only in CI, so nothing local says a survivor is waiting.
- **Fix:** add a test that drives the command the way the binary does — `crates/scaffold-release/tests/<module>.rs` calling `run` — and give a helper that shells out its program as a parameter, so its failure path is reachable without breaking the real tool for every other test. Exclude a mutant only when no test can cause it, by name in `.cargo/mutants.toml`, with the reason beside it.
- **Verify:** `git diff origin/main...HEAD > /tmp/pr.diff && cargo mutants -p scaffold-release --in-diff /tmp/pr.diff` reports `0 missed`. Run it before the push when the diff holds Rust; CI is otherwise the first to say.
- **Seen:** 14-12-2026, #326.

## `The job has exceeded the maximum execution time` in a mutation shard

- **Where:** the `Mutation shard N/M` jobs of the nightly `mutation` workflow. The jobs read `cancelled`, not `failure`, and the time-out is only in the job's annotations.
- **Error:** `The job has exceeded the maximum execution time of 1h0m0s`, with no `MISSED` line and no summary line from the package set that was running.
- **Cause:** the mutant set outgrew the limit. Every mutant runs the test suite of its crate, so the time grows with the number of mutants and with the time of one test run together: from 29-12 to 30-12-2026 `scaffold-core` gained 10% more mutants and each one took 43% longer.
- **Fix:** add shards to the matrix of `ci-mutation.yml`, the one place that holds the count, and check the new longest shard against the limit. Do not exclude mutants to save time. To see what grew, compare `Found N mutants` and `Unmutated baseline` in the logs of the last green run and the red one.
- **Verify:** the pull request that changes the workflow runs every shard; each job summary says `Shard N/M took X of its 90 minutes`, and no shard warns.
- **Seen:** 30-12-2026, #1142.

## `.mise.toml not found` in verify-release

- **Where:** `release`, the three `Verify the published release on …` jobs, step "Dry-run upgrade against the real release". It runs only after the release is published.
- **Error:** `.mise.toml not found in /home/runner/work/_temp/old`, before any download.
- **Cause:** the step builds a synthetic old consumer with `printf` and wrote its runner pin to `mise.toml`, but `upgrade` reads the pin from `.mise.toml` (`MISE_CONFIG` in `crates/scaffold-core/src/pins.rs`). Like the options above, the harness is not rendered from the code it exercises, so the move to `.mise.toml` did not reach it. v0.5.0 failed at an earlier step, so this one first ran on v0.5.1.
- **Fix:** write the pin to `.mise.toml` in `release.yml`. A rerun of verify uses the tag's `release.yml` and fails again, so the published version cannot be promoted: release the next patch.
- **Verify:** `cargo test -p scaffold-package-tests --test release_workflow --locked the_old_consumer` runs the step's setup lines and reads the pins with `scaffold_core::pins::read_pins`.
- **Seen:** 14-12-2026, v0.5.1, #363.

## Contract schema drift: docs for function which may panic missing Panics section

- **Where:** `Contract schema drift`, step "Lint the generator", which runs Clippy with `--features schema`.
- **Error:** `error: docs for function which may panic missing \`# Panics\` section` at `crates/scaffold-core/src/contract_schema.rs:17` and `:33`, with `-D clippy::missing-panics-doc` implied by `-D warnings`.
- **Cause:** `contract_schema.rs` is compiled only under the `schema` feature. The workspace Clippy command without `--all-features` does not enable it, so a new workspace lint reaches the generator only in the contract-schema job.
- **Fix:** document the generator's `expect` invariants with `# Panics` in `contract_schema.rs`. Run the workspace Clippy check with `--all-features` so feature-gated code is covered too.
- **Verify:** `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` and `cargo clippy -p scaffold-core --all-targets --features schema --locked -- -D warnings` pass.
- **Seen:** 16-12-2026, #470.

## `Docs drift` names `.opencode/plugins/handover/README.md: mise.toml` after an unrelated `mise.toml` change

- **Where:** `Docs drift`, step "Check the pages against the diff".
- **Error:** `The source below changed, and the page that describes it did not` followed by `.opencode/plugins/handover/README.md: mise.toml`.
- **Cause:** `.github/docs-map.txt` maps all of `mise.toml` to the handover README because that page describes `mise run test:handover`. A change to another task in `mise.toml`, such as `test:shell`, still counts as changing the whole file, even though the README is unaffected.
- **Fix:** when the change does not alter anything the handover README says, add a `Docs-Not-Needed: <reason>` trailer to a commit message (or use the `docs-not-needed` label) saying that only the unrelated task changed. When the handover task itself changed, update the README instead.
- **Verify:** `bash .github/scripts/check-docs-drift.sh <base>` prints the `Docs-Not-Needed:` reason and `Skipped, these pages were not touched: .opencode/plugins/handover/README.md`.
- **Seen:** 16-12-2026, #482.

## `docs/adr/README.md` has no row for an ADR because the index mirrors only the status word

- **Where:** `Build, test, lint`, `Test` step, `-p scaffold-package-tests --test adr`, test `every_adr_has_a_title_a_status_and_a_date_and_is_listed_in_the_index`.
- **Error:** ``docs/adr/README.md has no row `| [0039](0039-replace-the-hand-written-cli-parsers-with-clap.md) | Replace the hand-written CLI parsers with clap | Superseded | 2026-12-16 |`: add it, with the same title, status and date as the ADR``.
- **Cause:** an ADR's `- **Status:**` line may say `Superseded by [ADR-NNNN](…)`, but the index row must hold only the first word of the status (`Superseded`). The test builds the expected row from that word; writing the link into the index cell fails.
- **Fix:** put the link to the new ADR on the old ADR's Status line, and keep `Superseded`, `Proposed`, `Accepted` or `Deprecated` alone in the index status column.
- **Verify:** `cargo test -p scaffold-package-tests --test adr --locked`.
- **Seen:** 16-12-2026, #476.

## `could not fetch skill` fails `mise install --locked`

- **Where:** any job with the step "Install the pinned tools from the lock file". Seen in `CLI reference`, `OpenCode plugin tests`, `Contract schema drift` and `Build, test, lint`.
- **Error:** `usage@7.6.0: could not fetch skill skills/usage from the source repository: HTTP status server error (503 Service Unavailable)`, then `Failed to install packslip:github.com/jdx/usage@7.6.0: usage@7.6.0: declared skill(s) usage are not installed`.
- **Cause:** mise fetches the agent skill a tool installed through `packslip` declares, from `raw.githubusercontent.com`, and fails the whole install when that fetch fails. The binary itself was already downloaded.
- **Fix:** `skills.fetch = false` under `[settings]` in `mise.toml`. If the line is there and the error is back, check that the job reads that file. A 5xx on a tool's own release download is a different failure, and this setting does not help with it.
- **Verify:** with an empty `MISE_DATA_DIR` and `MISE_CACHE_DIR`, `mise -v install --locked usage` prints no line with `SKILL.md`.
- **Seen:** 25-12-2026 and 26-12-2026, #932.

## `which is neither in the new pkl/Pins.pkl nor in main's file`, green on a re-run

- **Where:** the `Test` step of `Build, test, lint`, test `pin_update_collect what_the_collect_script_writes_the_apply_script_accepts_and_applies`. Any script with `set -o pipefail` can fail the same way.
- **Error:** `refused: <path> uses the commit <sha>, which is neither in the new pkl/Pins.pkl nor in main's file`, although the commit is in the file.
- **Cause:** `printf '%s\n' "$list" | grep -q ...` under `pipefail`. `grep -q` leaves at its first match, the writer gets `SIGPIPE`, and the pipeline reports 141. It is a race on a short list and happens every time on a list larger than the pipe holds.
- **Fix:** `grep -q ... <<< "$list"`, or `grep -q ... < <(command)`.
- **Verify:** `mise run lint:shell` reports no SC2337 (ShellCheck 0.12.0 or later).
- **Seen:** 26-12-2026, #908; fixed by #933.
