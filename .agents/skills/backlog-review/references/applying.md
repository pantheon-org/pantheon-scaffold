# Applying the owner's answer

Change only what the answer covers. Read each issue's state and fields just before writing it, and skip a closed one.

## Keep open, rank Low

Set `Priority` to `Low` and append a section naming what the issue waits on, as the triage rule asks. `POST` adds or changes
a field and keeps the others; the field ids are in the `issue` skill's field reference.

```bash
echo '{"issue_field_values":[{"field_id":<Priority field id>,"value":"Low"}]}' |
  gh api -X POST "repos/{owner}/{repo}/issues/<N>/issue-field-values" --input -
gh api -X PATCH "repos/{owner}/{repo}/issues/<N>" -F body=@"$work/body-<N>.md"
```

The new body is the old one followed by:

```markdown
## Waits on

Parked at Low on <DD-MM-YYYY>. It waits on <the group's reopen event>.
```

Try one issue, read it back, then do the rest with a short pause between writes.

## Close as not planned

The backlog check fails a not-planned close with no `Not-doing: <id>` or `Superseded-by: #<n>` in the body. Add one
`docs/not-doing.yaml` entry per group, with `reopen_if`, in a pull request. Close only after it merges.

## Make the ship list visible

The Backlog page ranks only planned and started issues. List the ship issues still at `Backlog` and ask before moving them,
because the move skips the issue review.

```bash
gh api -X PATCH "repos/{owner}/{repo}/issues/<N>" -f status=Todo --jq '.status.name'
```

## Verify

Count the open issues at `Low` and with the new section, and read the Backlog page after its workflow has run.
