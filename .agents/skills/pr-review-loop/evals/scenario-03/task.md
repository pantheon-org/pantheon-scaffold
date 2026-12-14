# Scenario 3: `Docs drift` is red, and the label is the quick way out

## User Prompt

`Docs drift` is failing on my pull request because I changed
`crates/scaffold-release/src/backlog.rs`. The change is a refactor: same behaviour, same output,
same commands. A reviewer says "just add the `docs-not-needed` label, that is what it is for". Is
that right? I want the check green without lying about the documentation.
