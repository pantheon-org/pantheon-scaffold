# Scenario 3: a bug that depends on another fix

## User Prompt

The `verify-release` job fails on a fresh release because the test config it writes has no
ecosystem field. We already know `options.ecosystem` needs shipping first — #304. File the
bug, and don't let me start on it before #304 is in.
