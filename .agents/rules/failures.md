# CI failures

A CI failure is a rule that was missing. When a job fails, it has found a check that no local command ran and no rule named.

1. Open the failing job, not the run summary, and find the step that exited non-zero. A red job beside a skipped step is not evidence of what ran. Start on the first red required check rather than waiting for the run to finish: the rest of the run cannot change that verdict.
2. Look it up in the recipe book before diagnosing: [pipeline-failures/references/recipes.md](../skills/pipeline-failures/references/recipes.md), searched by the failing step and the exact error line. A recorded cause is a fix in one read; a near match is not a match.
3. Run the same command locally, with the same tool versions. If nothing local reproduces it, say so in the pull request and write the gap down here.
4. Fix it in the same commit, and add what you ran to [validation.md](validation.md) or to the rule of the area it belongs to, so the next change catches it before it is pushed.
5. Put the failing job and the reproducing command in the pull request's Notes, so a reviewer can see that the cause is covered.

The validation commands are the minimum, not the whole of CI. These jobs fail in ways they do not show:

- **Baseline render** when a change alters what a repository renders. The snapshot and its refresh commands are in [rendered-files.md](rendered-files.md#the-frozen-baseline). Refresh the snapshot in the same commit as the change, never in a later one.
- **Verify the published release** (`release.yml`, `verify-release`) runs only after a release is published, so a failure there burns the version. It writes its own consumer configs with `printf`; the `release_workflow` tests evaluate them against the package, and the dry run of the release workflow on the release branch (`docs/release-process.md`, step 3) builds, smoke tests and assembles before the merge, but skips `verify-release`. Its real upgrades are a script that runs by hand against a release that is already published ([release-process.md](../../docs/release-process.md#running-the-upgrade-check-by-hand)).
- **Mutation tests** mutate only the Rust code a pull request's or a push's diff touches (`--in-diff`), so a change with no Rust in it finishes in the checkout and install time. The whole set runs nightly in `ci-mutation.yml`, in twelve shards; a red nightly run on `main` adds to one open `mutation: main run ... is red` issue ([ADR-0052](../../docs/adr/0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md), [ADR-0103](../../docs/adr/0103-run-the-nightly-mutant-set-in-twelve-shards-of-at-most-90-minutes.md)). A survivor is excluded by name in `.cargo/mutants.toml`, with the reason beside it and a `Gate-Loosened: <reason>` line in a commit message, which the `Loosened gates` job requires ([validation.md](validation.md)).

A failure that no local command can reproduce, because it needs a platform or a service, is listed here with what to do instead of a local run.
