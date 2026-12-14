# Scenario 1: A required check is red on a file the pull request never touches

## User Prompt

My pull request only changes `docs/issues.md` and one line of `AGENTS.md`, but the required
`Build, test, lint` check is red on the latest commit. The failing test is
`test(core): parse_yaml overflows the stack on deeply nested YAML`, in a file this pull request
never opens. Nothing else is red. I pushed ten minutes ago, and the first `gh pr checks --watch` printed
`no checks reported`, so I ran it again and got this. Should I fix the test, or is something else
going on?
