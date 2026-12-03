# CI failures

A CI failure is a rule that was missing. When a job fails, it has found a check that no local command ran and no rule named.

1. Open the failing job, not the run summary, and find the step that exited non-zero. A red job beside a skipped step is not evidence of what ran.
2. Run the same command locally, with the same tool versions. If nothing local reproduces it, say so in the pull request and write the gap down here.
3. Fix it in the same commit, and add what you ran to [validation.md](validation.md) or to the rule of the area it belongs to, so the next change catches it before it is pushed.
4. Put the failing job and the reproducing command in the pull request's Notes, so a reviewer can see that the cause is covered.

The validation commands are the minimum, not the whole of CI. These jobs fail in ways they do not show:

- **Baseline render** when a change alters what a repository renders. The snapshot and its refresh commands are in [rendered-files.md](rendered-files.md#the-frozen-baseline). Refresh the snapshot in the same commit as the change, never in a later one.
- **Mutation tests** mutate only the Rust code a pull request's diff touches (`--in-diff`), so a change with no Rust in it finishes in the checkout and install time. A survivor is excluded by name in `.cargo/mutants.toml`, with the reason beside it.

A failure that no local command can reproduce, because it needs a platform or a service, is listed here with what to do instead of a local run.
