# Sorting a drifted file

Read the repository's file and the scaffold's render, then put each difference in one of three kinds. The kind decides who chooses.

| Kind | What it is | Who chooses | Usual recommendation |
|---|---|---|---|
| Cosmetic | Quoting, comments, key order, a renamed step, a different `name:`. The runner compares YAML by value, so most of these never appear; the ones that do are in non-YAML files. | You | overwrite |
| Pin or timeout | A different action commit, image digest, tool version or `timeout-minutes`, with the same steps doing the same things. | You | overwrite: the scaffold's pins are kept current by its own updater |
| Behaviour | A step, trigger, permission, condition or ignore rule that exists on one side only, or does something different. | The owner | keep, unless the owner agrees to lose the behaviour |

## How to tell a pin from a behaviour

A pin changes a string inside a step that exists on both sides: `actions/checkout@<sha>` against `actions/checkout@v4`, an image digest, a version. A behaviour changes the number of steps, an `if:`, `on:`, `permissions:`, `env:` or what a `run:` block does.

When the explanation says a list has a different number of items, or two `run:` strings differ, open both files. Read the extra steps and answer: what does the repository lose if they go?

## Files that need a second look

- **`.gitignore`**: a different list. Compare the two and look for secrets and local state (`.env`, `.env.keys`, `*.pem`, `.context/`). If the scaffold's file would stop ignoring one, keep the repository's file.
- **Release workflows** (`release-please.yml` and similar): a step that merges the release pull request, a trigger, or a token the scaffold's file does not use is behaviour. The scaffold renders release automation separately (`release-automerge.yml`), so a merge step in the old file is often redundant, but say so to the owner and let them confirm.
- **Security and policy files** (`.plumber.yaml`, `.betterleaks.toml`, scanner configs): a threshold, an allow-list or a disabled rule is the repository's policy. Keep it unless the owner chooses the scaffold's.
- **Review-bot workflows** (`pr-agent.yml`): an `if:` that gates on fork, draft or author association is behaviour; a different image digest is a pin.

## What to write in the pull request

One line per drifted file: the path, `kept` or `overwritten`, and the reason in a clause. Name the owner's answer for each behaviour row. Name the issues filed for the kept files' additions (step 6 of the skill), or say the additions are the repository's own. The reviewer should be able to approve the decisions without opening the diff.
