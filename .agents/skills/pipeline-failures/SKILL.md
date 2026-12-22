---
name: pipeline-failures
description: >-
  Diagnose a red CI job, check whether this repository has met the failure before, apply the recorded fix, and write a new recipe when the cause is new. Use this whenever a workflow, job, check or required status is failing or blocking a pull request, when someone asks "why is CI red", "has this failed before" or "fix the pipeline", and after any CI fix, so the next person gets the answer without the investigation. Use it before rerunning a failed job.
---

# Pipeline failures

A red check is either a new mistake or a known one. This skill tells the two apart cheaply, and turns the second into a lookup.

## When to use

Use it when any of these is true:

- A workflow job, required status check or merge-blocking check is red.
- A pull request cannot merge because a check failed, or because it is waiting for one that will not report.
- Someone asks whether a failure has happened before, or what the fix was.
- You have just fixed a CI failure: the recipe is part of the fix.

## When not to use

Do not use it for a test that fails locally and that CI has never run: fix the test. Do not use it to rerun a job — a rerun that passes teaches nothing and hides the cause. Do not use it to decide that a check should be skipped or made non-required; that is a ruleset decision, and it is recorded as one.

## 1. Read the failing job, not the run summary

The run summary shows a red job; the job's log shows the step that exited non-zero, and often a step beside it was skipped. Read the job:

```bash
gh pr checks <pr> --watch
gh run view --job <job-id> --log-failed
```

Take the job id from the check's own URL, never the run id. A red job beside a skipped step is not evidence of what ran.

Start on the first red required check; do not wait for the run to finish. The jobs still running cannot change the verdict of the one that already failed, and the run takes minutes you could spend fixing. Read that job, apply the fix, push, and let the new run cover the rest. Wait for the whole pipeline only when the cause is genuinely unknown and a second red job would change the diagnosis — two failures in the same area often share one cause, and fixing the first alone would hide it.

## 2. Look it up before diagnosing

The recipe book is indexed by symptom, because the symptom is what you have. Search the step name and the exact error line together:

```bash
grep -ni "was edited by hand" references/recipes.md
grep -ni "<step name>" references/recipes.md
```

A match gives the cause and the fix in one read. A near match is not a match: two failures can share a step and have different causes, and applying the wrong recipe wastes more time than diagnosing from scratch.

## 3. Reproduce locally with the same versions

Run the command the step ran, with the versions CI used. A failure you can reproduce is a failure you can test a fix against.

```bash
./target/debug/pantheon-scaffold check .scaffold/config.pkl --allow-local-package pkl
```

If nothing local reproduces it, say so in the pull request and record that fact in the recipe. A failure nobody can reproduce is a failure nobody can fix, and the gap belongs in writing rather than in someone's memory.

## 4. Apply the fix, then prove the cause is gone

A recipe is a hypothesis until it holds here. Apply it, then rerun the command that failed, not a proxy for it. When the recipe's fix and this failure's cause disagree, trust the evidence and record the correction in the recipe.

## 5. Write the recipe in the same commit

A new cause needs a new entry in [references/recipes.md](references/recipes.md), added in the same commit as the fix. The recipe is part of the fix, because the next failure is the one that costs nothing.

Each entry has six fields:

- **Symptom** as the heading: the exact line or step name a reader would search for.
- **Where:** the job and the step.
- **Error:** the line quoted, not paraphrased.
- **Cause:** what was actually wrong, one level below the symptom.
- **Fix:** what to change, and where the change belongs.
- **Verify:** the command that proves it is fixed.
- **Seen:** the date and the pull request, so a stale recipe can be recognised.

BAD: `CI failed on .rumdl.toml`

GOOD: `.rumdl.toml was edited by hand since the last render`

WHY: the first describes the alarm, the second describes the fault. Only the second is greppable from the error line, and only the second points at the cause: a rendered file changed without its Builtin.

## 6. The failure is usually a missing rule

The repository's failures rule says a CI failure is a check that no local command ran and no rule named. When the recipe is a new class rather than a one-off, add the local command to `validation.md` or to the rule of the area, so the next change catches it before it is pushed. A recipe that only helps after the push is half a fix.

## Where a failure goes

Three containers, and they do not overlap:

- **A recipe here** for a failure that is understood and fixed. The cause is known and the fix is verified, so the entry is a runbook rather than a to-do.
- **A risk register entry** for a risk knowingly left unfixed. The failure is understood and the fix is deferred; the entry records what is being accepted, and until when.
- **A tech-debt entry** for a shortcut taken to get green. The check passes for a reason that will not hold, and the entry records the cost of the shortcut.

This repository keeps neither a risk register nor a tech-debt file today. When it gains one, a recipe whose fix is a workaround points at the entry: the recipe keeps the symptom that gets grepped, and the entry owns the debt and its owner.

## Anti-patterns

- **Rerunning first.** It destroys the evidence and sometimes the only reproduction.
- **Editing the generated file.** It is overwritten, and `check` fails on the drift. Change the Builtin or the preset that renders it.
- **Muting the check.** A required check that is skipped blocks every pull request; a check made non-required stops protecting anything.
- **Recording the workaround as the fix.** The workaround goes in the pull request's notes; the recipe holds the cause.
- **Cargo-culting a near match.** Same step, different cause: diagnose instead of applying.

## References

- [Recipe book](references/recipes.md) — one entry per cause this repository has met, with its fix and the command that proves it.
