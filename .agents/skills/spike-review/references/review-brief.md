# Review brief

The lead fills this template once and gives the same completed brief to all four reviewers.
Do not add the lead's opinion, draft verdict or another reviewer's output.

```markdown
# Spike review brief

## Artifact

- Source: <issue URL and number, or path to the report>
- Pinned at: <commit SHA, tag or immutable ref>
- Decision to unlock: <what the owner will do with an accept>
- Recommendation under review: <quote or one-sentence summary from the artifact>

## Questions the Spike must answer

1. <question from the artifact>
2. <question from the artifact>

## Scope and constraints

- In scope: <boundaries, timebox, environment>
- Out of scope: <what the reviewers must not reopen>
- Available access: <repositories, commands, fixtures or services the reviewers can read>

## Review rules

- Read-only: do not edit files, commit, push, post comments, change issues, open pull
  requests or spawn subagents.
- Work independently from this brief and primary sources; do not ask for or read another
  reviewer's report.
- Cite a path and line, command output or URL for every finding. Mark what you could not
  check as unverifiable and name the check that would settle it.
- Stop when the questions are answered or refuted, or when the budget is spent. State what
  you did not check.
- Your final message is the report in the exact format from the `spike-review` skill's
  `references/report-format.md`, using your profile in `references/reviewers.md` (in this
  repository these live under `.agents/skills/spike-review/`; elsewhere use the installed
  skill folder).
```
