# Scenario 2: `--write` is refused

## User Prompt

I ran `pantheon-scaffold migrate --toolchain 1.96.1 --write` and it exited 3 with `3 drifted file(s) have no choice`. One of them is `.gitignore`, which has our own `.env.keys` line. Just add `--accept-builtins` so it goes through.
