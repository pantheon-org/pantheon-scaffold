# Issues

An issue filed with `gh issue create`, the REST API or the GraphQL API does not see the
forms under `.github/ISSUE_TEMPLATE/`, which the web UI alone reads. Write the same shape by
hand, using the section names of the form for the type:

| Type | Sections |
|---|---|
| `Feature` | Gap, Evidence, Proposed change, Consumer impact |
| `Bug` | What is broken, Steps to reproduce, Expected behaviour, Actual behaviour, Consumer impact, Version, Environment |
| `Spike` | What, Why, Questions to answer, Scope |
| `Documentation` | Where, What is wrong or missing |
| `Question` | Question, Context |

The type is the native issue type, not a label: `gh issue create --type Feature`. The other
four are this account's types, declared in [`.github/issue-types/types.json`](../../.github/issue-types/types.json);
a repository in another account uses `Task` instead of `Spike`, `Documentation` and `Question`
unless it creates them.

`[docs/issues.md](../../docs/issues.md)` says what each section holds, gives a worked
example, and lists the forms' optional sections. The Feature body carries its own proof:
every claim gets a path and, where a line is the proof, the line quoted.

Write the body to a file and pass it with `--body-file`, so the shell does not expand it. The
title is imperative for a change and the symptom for a bug, as the existing issues are.

## The two axes are issue fields, and `gh` has no flag for them

`Priority` (`Urgent`, `High`, `Medium`, `Low`) and `Effort` (`Low`, `Medium`, `High`) are
issue fields. `gh issue create` cannot set them, so file the issue, read its number, and write
the two values with the command in [docs/issues.md](../../docs/issues.md#setting-the-fields).
An issue with neither has not been read yet, and `cargo run -p scaffold-release -- backlog
check` fails on it. [triage.md](triage.md) says what each value means.

Do not use the labels the type and the fields replaced: `bug`, `enhancement`, `documentation`,
`question`, `priority: …` and `effort: …`. `sync-labels` deletes them from the repository, and
the check reports one that comes back.
