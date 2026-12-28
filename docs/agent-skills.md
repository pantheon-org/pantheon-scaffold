# Agent skills

The shared skills live under `.agents/skills/`, one folder per skill. This page covers the layout, the grade a skill must reach before it is merged, and how to run the auditor that decides it.

## Layout

`migrate-repository` is the one skill the runner embeds (`pantheon-scaffold skill`), so a change to it changes the binary ([ADR-0040](adr/0040-ship-the-migrate-skill-inside-the-runner.md)).

`onboarding-report` assesses a public repository against the scaffold and posts the report on its Spike ([#968](https://github.com/pantheon-org/pantheon-scaffold/issues/968)). Its report is checked and posted by the scripts in its `scripts/` folder, tested in `tests/shell/`.

`project-retrospective` looks back at this repository over a period and writes a private report on its shape, health and quality ([#985](https://github.com/pantheon-org/pantheon-scaffold/issues/985)). Its scripts collect the figures, validate the report, compare it with the last one, recheck the issues it cites and render it; they only read, and are tested in `tests/shell/`. After a minor release the same skill writes a one-page release review, with its own template and schema: it accounts for every action the last report left open, shows which consumers have the previous release, and proposes at most five issues for the next round, which are filed only after the owner approves them ([#1012](https://github.com/pantheon-org/pantheon-scaffold/issues/1012)).

`backlog-review` reads every open issue and reports what must ship for the project to be clean, what is done, what to park and why the list grows. It changes the tracker only after the owner answers ([#1055](https://github.com/pantheon-org/pantheon-scaffold/issues/1055)).

```text
.agents/skills/<name>/
├── SKILL.md              # the procedure: when to use it, the steps, the anti-patterns
├── references/           # read on demand, not loaded with SKILL.md
├── assets/               # optional: templates and schemas for structured artifacts
├── scripts/              # optional: validation scripts for structured artifacts
└── evals/                # the scenarios the auditor grades
    ├── instructions.json
    ├── summary.json
    └── scenario-01/
        ├── task.md
        ├── capability.txt
        └── criteria.json
```

`SKILL.md` carries `name` and `description` in its frontmatter. The description is the trigger: it says what the skill does and when to reach for it, because nothing else is read until the skill is chosen.

A skill is stored once, under `.agents/`, and linked everywhere else ([agent-artifacts.md](../.agents/rules/agent-artifacts.md)). `.claude/skills` is a symlink to it and `.opencode/opencode.jsonc` lists it, so a copy in a tool-specific folder is a second version that will drift.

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

The same two commands run in CI on every pull request, once per folder under `.agents/skills/`, through [`.github/scripts/audit-skills.sh`](../.github/scripts/audit-skills.sh) (the `Audit skills` job of `ci.yml`). The job fails on a structure error or a grade below B, and warns below A without failing, which is the policy the `audit-skill` Builtin gives a consumer. The `skills-audit` step of the `hk` pre-push hook runs the same script when a push changes a file under `.agents/skills/`, so a skill below B is caught before it is pushed. The hook sets `AUDIT_SKIP_UNAVAILABLE=1`: when `jq` is missing, or `pantheon-skill-auditor --version` fails (the auditor is absent, or a mise shim answers with "No version is set"), the script prints one message naming the cause and the `mise use -g github:pantheon-org/pantheon-skill-auditor` fix, grades nothing and exits 0, and the job is the gate. Without the variable, as in CI, an auditor that cannot run fails the job.

On a pull request from this repository that adds or changes a skill, the job also posts one comment, updated in place on every push, marked `<!-- skill-audit-report -->`. It has one row per changed skill: the result (pass, warn below A, or fail), the grade, the score with its nine dimensions, the number of `evals/scenario-*` folders and the instruction coverage from `evals/summary.json`. A skill the pull request does not touch is not listed, and a pull request that touches no skill gets no comment. The comment does not change the pass and fail rules. A pull request from a fork or from Dependabot has a read-only token, so it gets no comment; the grades stay in the job log and the job summary. The script writes the report when `AUDIT_BASE` (the base commit) and `AUDIT_COMMENT_FILE` are set; the workflow sets both.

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

## Structured artifacts

When a skill creates or updates a Markdown artifact with a machine-checkable shape — YAML frontmatter fields, a table with fixed columns, any sub-structure a schema can describe — it ships three things besides the prose:

1. **A YAML template** under `assets/templates/`, with example values and comments explaining each field. It is what an author copies from.
2. **A JSON schema** under `assets/schemas/`, stating the same shape as enforceable constraints (`type`, `enum`, `pattern`, `required`, `minLength`, …). It is the source of truth the template illustrates.
3. **A validation script** under `scripts/validate-*.sh`, checking a real artifact against the schema. It reads the constraints from the schema at runtime (with `jq`), not from a second copy in shell: constraints written in both places drift silently the first time one is edited without the other.

`SKILL.md` names all three explicitly — the template and schema under **Prerequisites**, the script under **Scripts**, and the step that runs it under **Workflow**, at least before committing and ideally from a pre-commit hook.

A plain-prose artifact needs none of this (its frontmatter still follows the shared convention), and a skill that only reads artifacts rather than creating or updating them does not need it at all. One template and one schema per structured shape; add a second script only when the artifact has another independent invariant to check, such as row survival as well as row well-formedness.

### Anti-patterns

- **Hardcoding the schema in the validation script.** `[[ "$type" =~ ^(Deferred|Shortcut)$ ]]` next to a schema that also lists `Accepted Risk` and `Open Decision` disagrees with it the moment either is edited, and nothing notices until a malformed artifact ships. Read the enum from the schema instead (`jq -r '.properties.type.enum | join("|")' "$SCHEMA"`).
- **Shipping a template or schema that `SKILL.md` never mentions.** Nobody creating the artifact for the first time discovers the files and improvises the shape from memory.

### State what enforces a rule, and how far

When a skill's artifact has an immutability or append-only rule, state two things separately for each rule:

- **What mechanism enforces it, and at what boundary.** A local pre-commit hook stops a normal local git workflow only; it does not stop a commit from a web UI or API, `git commit --no-verify`, or a machine without the hook. Say so rather than letting "there is a hook" imply more coverage than it has.
- **Which parts are convention only.** A guard that checks one property (a row survived) does not mean every property the rule implies is checked (nothing else in the row changed). If a rule is deliberately unenforced past a point, say so, and say why it still matters: an honest gap is more useful than a false sense of completeness.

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
- [skill-authoring](https://github.com/pantheon-org/claude-code-personalities/blob/main/.agents/instructions/skill-authoring.md) — the source of the structured-artifact rules.
