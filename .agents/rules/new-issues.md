# New issues

The backlog grew faster than it shrank: 497 issues opened and 377 closed between 01-12-2026 and 28-12-2026. The owner set these three rules on 28-12-2026 to stop that.

1. No new `Feature` and no onboarding `Spike` until the issues to ship, listed below, are closed.
2. File an issue only for a bug that reaches consumers or a check that misleads. Anything else is a line in the pull request's Notes.
3. A finding that takes under an hour to fix (`Effort: Low`) is fixed in the pull request that found it, in its own commit.

A bug reaches consumers as [consumer-impact.md](consumer-impact.md) says. A check misleads when it passes without having checked, fails for no fault, or lets through what it exists to stop.

The rules are about what an agent or a person files on their own account. Work the owner asks for, or approves from a report's proposals, still gets its issue, because every pull request names one ([pull-requests.md](pull-requests.md)). Issues the workflows file are unchanged.

## The issues to ship

Twenty-two, as agreed on 28-12-2026. The tracker says which are still open; nothing here records it.

- Upgrade the four tool repositories: #1024, #1040, #1041, #1042, #1043.
- Checks that mislead: #962, #959, #874, #943, #1023, #935, #951, #866.
- Bugs consumers hit: #979, #942, #944, #955, #886, #878, #786, #978, #980.

When all are closed, rule 1 ends: delete it and this list in the change that closes the last one.
