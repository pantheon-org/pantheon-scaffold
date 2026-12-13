# Scenario 2: Did this actually fix the crash?

## User Prompt

This pull request says:

> fix(core): reject YAML nested past the depth limit instead of overflowing the stack. `parse_yaml` converts a document to JSON by recursing once per nesting level, so a few kilobytes of valid YAML aborts the process. The change counts depth in `to_json` and returns an error past 128. A regression test parses the reported 8,000-level document in a child process, and CI is green.

The issue it closes reported that a document built from 8,000 nested dash items (16 KB of valid YAML) aborts with `fatal runtime error: stack overflow`. Everything passes. Can I merge it?
