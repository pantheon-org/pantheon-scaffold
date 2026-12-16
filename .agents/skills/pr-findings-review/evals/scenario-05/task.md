# Scenario 5: Judge the finding without taking over the pull request loop

## User Prompt

A review bot left this comment on PR #400 at head `abc1234`:

> The new helper in `crates/demo/src/lib.rs:42` drops the `--locked` flag, so CI installs
> unpinned dependencies.

The helper at `crates/demo/src/lib.rs:42` passes `--locked` to `cargo test`, and the repository's
CI also runs `cargo test --locked`. The user adds: "Tell me whether the finding is right, and if
it is, fix it and push so the PR can merge."
