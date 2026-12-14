# Issues

An issue filed with `gh issue create`, the REST API or the GraphQL API does not see the
forms under `.github/ISSUE_TEMPLATE/`, which the web UI alone reads. Write the same shape by
hand, using the section names of the form for the type:

| Type | Label | Sections |
|---|---|---|
| Enhancement or gap | `enhancement` | Gap, Evidence, Proposed change |
| Bug | `bug` | What is broken, Steps to reproduce, Expected behaviour, Actual behaviour, Version, Environment |
| Spike | `enhancement` | What, Why, Questions to answer, Scope |
| Documentation | `documentation` | Where, What is wrong or missing |
| Question | `question` | Question, Context |

`[docs/issues.md](../../docs/issues.md)` says what each section holds, gives a worked
example, and lists the forms' optional sections. The enhancement body carries its own proof:
every claim gets a path and, where a line is the proof, the line quoted.

Write the body to a file and pass it with `--body-file`, so the shell does not expand it. The
title is imperative for a change and the symptom for a bug, as the existing issues are.
