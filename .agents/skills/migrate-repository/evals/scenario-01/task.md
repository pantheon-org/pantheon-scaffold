# Scenario 1: Five drifted files after a dry run

## User Prompt

I ran `pantheon-scaffold migrate` on my Bun repository and it says 5 drifted: `plumber.yml` (a 5 minute timeout and different action commits), `pr-agent.yml` (a different image digest and a longer `if`), `release-please.yml` (6 steps against 8), `.gitignore` and `.plumber.yaml`. Nothing is written yet. Please take it from here.
