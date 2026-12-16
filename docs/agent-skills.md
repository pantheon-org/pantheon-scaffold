# Agent skills

The shared skills live under `.agents/skills/`, one folder per skill. This page covers the layout, the grade a skill must reach before it is merged, and how to run the auditor that decides it.

## Layout

`migrate-repository` is the one skill the runner embeds (`pantheon-scaffold skill`), so a change to it changes the binary ([ADR-0040](adr/0040-ship-the-migrate-skill-inside-the-runner.md)).

```text
.agents/skills/<name>/
├── SKILL.md              # the procedure: when to use it, the steps, the anti-patterns
├── references/           # read on demand, not loaded with SKILL.md
└── evals/                # the scenarios the auditor grades
    ├── instructions.json
    ├── summary.json
    └── scenario-01/
        ├── task.md
        ├── capability.txt
        └── criteria.json
```

`SKILL.md` carries `name` and `description` in its frontmatter. The description is the trigger: it says what the skill does and when to reach for it, because nothing else is read until the skill is chosen.

A skill is stored once, under `.agents/`, and linked everywhere else ([agent-artifacts.md](../.agents/rules/agent-artifacts.md)). `.claude/skills` is a symlink to it and `opencode.jsonc` lists it, so a copy in a tool-specific folder is a second version that will drift.

## The gate

A skill is not ready to merge below **B**, which is 112 of 140, and the `Audit skills` job of `ci.yml` fails a pull request that adds or changes one below it. Grades are A+ to F, and the score is the sum of nine dimensions:

| Dimension | Max | What it rewards |
|---|---|---|
| D1 knowledge delta | 20 | What an expert would not already know; penalises tutorial material |
| D2 mindset and procedures | 15 | A "When to use" and a "When not to use", imperative steps |
| D3 anti-pattern quality | 15 | Named anti-patterns, BAD/GOOD contrasts, the reason behind a rule |
| D4 specification compliance | 17 | A description long enough to trigger; no harness-specific paths |
| D5 progressive disclosure | 15 | A short `SKILL.md` with detail moved into `references/` |
| D6 freedom calibration | 15 | Specific instructions rather than hedged ones |
| D7 pattern recognition | 10 | A description over 200 characters |
| D8 practical usability | 15 | Runnable commands and code blocks with a language |
| D9 eval validation | 20 | The `evals/` layout below |

None of this replaces judgement: a B is the floor, not the goal.

## Running the auditor

`pantheon-skill-auditor` is not pinned in `mise.toml`. Download the release for your platform from [its releases page](https://github.com/pantheon-org/pantheon-skill-auditor/releases), check it against the release's checksums or attestation before you unpack it, and put the binary on your `PATH`. Then run both commands from the repository root:

```bash
pantheon-skill-auditor validate structure --allow-dirs=evals ./.agents/skills/<name>
pantheon-skill-auditor evaluate ./.agents/skills/<name> --json
```

`validate structure` exits 0 clean, 1 error, 2 warning. `evaluate` prints a grade and the per-dimension score.

The same two commands run in CI on every pull request, once per folder under `.agents/skills/`, through [`.github/scripts/audit-skills.sh`](../.github/scripts/audit-skills.sh) (the `Audit skills` job of `ci.yml`). The job fails on a structure error or a grade below B, and warns below A without failing, which is the policy the `audit-skill` Builtin gives a consumer. The `skills-audit` step of the `hk` pre-push hook runs the same script when a push changes a file under `.agents/skills/`, so a skill below B is caught before it is pushed. Without the auditor or `jq` on the `PATH` the step prints that it is skipping and passes: the job is the gate.

**Pass the path with `./` or as an absolute path.** A bare relative path is read as a skill name under `skills/`, so `evaluate .agents/skills/<name>` fails with `scoring failed: No such file or directory` and looks like a broken skill. `--allow-dirs=evals` stops `validate` warning that the eval folder is an unknown directory.

`--store` writes the result to `skills/<domain>/<name>/.audits/`. This repository does not use it: the skills are not published, and a stored audit is only read by the catalogue a published toolkit generates.

## The eval layout

D9 is 20 of the 140 points and is the easiest to lose, so start here.

`instructions.json` is the list of things the skill must teach. Each entry is an object, not a string, because D1 reads `why_given`:

```json
{
  "instructions": [
    {
      "instruction": "Search the book by symptom before diagnosing.",
      "why_given": "new knowledge"
    }
  ]
}
```

`why_given` is `new knowledge` or `preference` for at least 70% of the entries.

`summary.json` records how much of that list the scenarios exercise. Below 80% loses points:

```json
{ "instructions_coverage": { "coverage_percentage": "100" } }
```

Each `scenario-NN/` needs all three files:

- `task.md` — the prompt, under a `# Scenario N:` heading and a `## User Prompt` heading.
- `capability.txt` — one sentence naming the capability under test.
- `criteria.json` — a checklist whose non-failure items sum to exactly 100, plus at least one `failure_check` item describing a behaviour the response must not show.

```json
{
  "context": "Why this scenario exists.",
  "type": "weighted_checklist",
  "checklist": [
    { "name": "Short label", "description": "What a good result does.", "max_score": 40 },
    { "name": "Must not happen", "description": "The failure.", "failure_check": true }
  ]
}
```

Three valid scenarios is the threshold for the full D9 score. A criteria file whose scores sum to 99 or 101 is treated as invalid and only warns, so the number is worth checking by hand.

## One format, not two

`skill-creator` writes `evals/<case>/prompt.md`, `case.yaml` and `graders/`, which is the Claude Code plugin format. The auditor does not read it: the same evals, converted to `scenario-NN/`, scored 17 of 20 on D9 where the plugin layout scored 4. Use the auditor's layout here, and do not keep both, because two descriptions of one test drift apart.

## Writing for the reader, not the score

The dimensions reward two things that make a skill better anyway: saying when *not* to use it, and explaining why a rule exists instead of stacking imperatives. A page of MUSTs scores worse than a page of reasons, because D3 and D6 both read the *reasoning* rather than the volume.

What scores badly is a `SKILL.md` that repeats tutorial material (D1), references `.agents/` or `../` paths outside a code block (D4), or grows past a few hundred lines without moving detail into `references/` (D5).

## Where a lesson goes

A CI failure goes in a recipe ([pipeline-failures](../.agents/skills/pipeline-failures/references/recipes.md)). A rejected option goes in [the not-doing record](not-doing.md), whose source is `not-doing.yaml` and which states the event that would reopen each one. A rule that must hold every time goes in `.agents/rules/`. A reference an author needs while doing the work goes here. A session result that only informed a change stays in `.context/`, which is not committed. A gap in the scaffold becomes an issue; an environment quirk that is not the repository's becomes a note in the pull request, not a file.

## References

- [pantheon-skill-auditor](https://github.com/pantheon-org/pantheon-skill-auditor) — the framework, its scoring, and the validator.
- [port-audit](../.agents/skills/port-audit/SKILL.md) — a skill with three scored scenarios, as a worked example.
- [pr-findings-review](../.agents/skills/pr-findings-review/SKILL.md) — a skill whose anti-patterns are findings that passed review here and were wrong, each with the reason it looked right; the same rules reach the pr-agent Builtin through `.pr_agent.toml`.
- [pr-review-loop](../.agents/skills/pr-review-loop/SKILL.md) — the queue and loop around `pr-findings-review` and `pipeline-failures`: checks, comments, fixes, push and replies to green.
- [spike-review](../.agents/skills/spike-review/SKILL.md) — a read-only four-reviewer gate that turns a completed Spike's evidence into accept, return for evidence, reject or decision needed.
- [pipeline-failures](../.agents/skills/pipeline-failures/SKILL.md) — a skill whose references hold a growing recipe book.
- [work-issue](../.agents/skills/work-issue/SKILL.md) — a skill that validates an issue before code and maps its status transitions onto the tracker's native signals.
