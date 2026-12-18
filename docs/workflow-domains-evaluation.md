# Domain-grouped workflows and duplicates of a Builtin

Issue [#569](https://github.com/pantheon-org/pantheon-scaffold/issues/569), a Spike. Investigation only: no code, option
or rendered file changed. Checked on 18-12-2026 against `main` at d6df158 and against the checkouts of the four
`pantheon-*` repositories and `claude-code-personalities` (their `HEAD` in the local clones, and the remote workflow list of personalities), plus the workflow files of
`thoroc/git-mirror` and `thoroc/all-lights-green` read from GitHub.

## Recommendation

1. **Grouping by domain already exists; finish it rather than build it.** `options.workflowLayout` renders one workflow
   with one job per tool for two recipes, `analysis` (zizmor, agnix, aislop, plumber) and `testing` (rust-ci,
   inline-scripts, scaffold-check), and a consumer's Preset reaches each job through `amendJob`. What is missing is
   small: the `ctxharness` builtin (`agent-docs.yml`) is in no recipe although it has the recipes' exact triggers, and
   the default layout is `separate`, so every consumer measured here (all four that have a `scaffold.pkl`) still gets eight separate files for two
   domains. Add `ctxharness` to `analysis` and make `merged` the default, moving existing consumers on `upgrade`
   ([ADR-0048](adr/0048-render-the-analysis-and-testing-recipes-by-default.md), issue
   [#579](https://github.com/pantheon-org/pantheon-scaffold/issues/579)).
2. **Do not name domains in `options.without`.** `without` keeps taking builtin names. A domain is a layout, not a switch:
   the job still goes when its builtin is left out, and an empty recipe renders no file. A second set of names would be a
   rename of nothing, and every consumer's `without` list would need a migration for no gain.
3. **Detect a per-repo file that duplicates a Builtin in `migrate` and `check`**, by reading the tools the file runs,
   including through `mise run <task>` and package scripts, against a list each builtin carries in the contract
   ([ADR-0049](adr/0049-detect-per-repo-files-that-duplicate-a-builtin.md), issue
   [#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577)). A consumer can ignore a finding with an option.
4. **Replacing a whole job from a Preset stays a separate Feature**
   ([#576](https://github.com/pantheon-org/pantheon-scaffold/issues/576)): adding jobs and changing a job's fields
   (steps, env, runner, timeout) is what Presets do today.

The three decisions need an owner. ADR-0048 and ADR-0049 are `Proposed`; nothing in them is binding until accepted.

## What each question found

### Which Builtins overlap, and which per-repo files overlap a Builtin?

Between Builtins there is little unplanned overlap. The pairs that look alike are already resolved by an option, not by
a grouping:

| Pair | How it is resolved today |
|---|---|
| `pr-agent` and `coderabbit` | `options.reviewBot` (`resolvedReviewBot()` picks one) |
| `dependabot` and `renovate` | `options.updater` |
| `rust-ci` and `mise-ci` | `mise-ci` renders only when `miseTasks` names a task, and is kept out of the `testing` recipe on purpose |
| `betterleaks` and `kingfisher` (`secrets`) | two scanners in one workflow by design, with different jobs |
| `aislop`, `ctxharness`, `agnix` | different checks of the same area (code slop, agent-document drift, agent configuration); they do not repeat each other |

The overlap that shows up is between a Builtin and a file the consumer already had:

| Repository | Per-repo file | Builtin it repeats | How it repeats it |
|---|---|---|---|
| `claude-code-personalities` | `.github/workflows/ai-hygiene.yml` | `agent-docs.yml` (ctxharness) and `aislop.yml` | runs `mise run ctx` and `mise run slop:changes` or `slop:check`; the tasks in `mise.toml` are `ctxharness run --no-trend` and `aislop ci`. It also composes one report, which no Builtin does yet ([#561](https://github.com/pantheon-org/pantheon-scaffold/issues/561)) |
| `thoroc/git-mirror` | `plumber.yml`, `pr-agent.yml`, `kingfisher.yml` | `plumber`, `pr-agent`, `secrets` | calls `getplumber/plumber`, the `pragent/pr-agent` image and kingfisher directly. No `scaffold.pkl` was found in it |
| `pantheon-adr`, `pantheon-journal`, `pantheon-skill-auditor` | none | none | no duplicate; each has `release.yml` and the like, which no Builtin renders |

The personalities case matters most, because `migrate` listed `ai-hygiene.yml` under `per-repo` in the dry run for
[#337](https://github.com/pantheon-org/pantheon-scaffold/issues/337), said nothing about the Builtins that run the same
tools, and the file is still on that repository's `main` beside the rendered `aislop.yml` and `agent-docs.yml`. A scan of that workflow's own text finds neither tool, since both are behind `mise run`.

### Would a domain grouping help a consumer choose what to turn on, or only rename things?

It helps the layout, not the choice. A consumer turns tools on and off by builtin name, and no consumer measured here
sets `without` or `workflowLayout`: `scaffold.pkl` of `pantheon-adr`, `pantheon-journal`, `pantheon-skill-auditor`
and `claude-code-personalities` contains neither. What a consumer sees is the file count and which checks share a run:

| Domain | Builtins | Files today | Files with the recipe |
|---|---|---|---|
| analysis | zizmor, agnix, aislop, plumber, ctxharness | 5 | 1 |
| testing | rust-ci, inline-scripts, scaffold-check | 3 | 1 |

Which builtins can share a file is decided by the file, not by the tool, because triggers, `paths` filters and the
schedule belong to the workflow. Read from this repository's rendered workflows:

| Group | Triggers | Can be one file? |
|---|---|---|
| zizmor, agnix, aislop, ctxharness, no-cache-files | `pull_request` and `push` on main | yes; `no-cache-files` can wait because it gains nothing alone |
| plumber | the same, plus a weekly `schedule` | already in `analysis`; the recipe keeps the schedule on plumber's job |
| rust-ci, inline-scripts | the same pair | yes (`testing`); `scaffold-check` joins on pull requests only |
| conventional-commits, pr-issue | `pull_request`, with different `types` lists | possible, but the merged file would re-run conventional-commits on `labeled`; leave for later |
| secret-scan, cargo-deny | pull request, push, schedule and dispatch | they differ from each other by permissions and schedule use; keep separate |
| scorecard | push and schedule; the Scorecard API restricts a whole workflow | keep separate (recorded in `docs/workflow-layer.md`) |
| release-please, release-automerge, release-bump, promote | push, schedule, `workflow_run` | cannot share a file; they are a release domain by name only |

So the recommendation is to complete the two recipes that already fit and to name no new ones from this evidence.
Agent documents (`ctxharness`, `agnix`) land in `analysis`, because `agnix` is already there.

[ADR-0047](adr/0047-gate-required-checks-at-the-job-level-on-changed-paths.md) (Proposed) gates each recipe job on the
categories it needs and says that `agent-docs` must see every change; both fit a merged `analysis`, where an ungated
job simply has no `if` over the `changes` job.

### Can `migrate` detect a per-repo file that duplicates a Builtin?

Yes, with two inputs the runner does not read today. Today `migrate` marks a file `per-repo` when the contract does not
list its path (`crates/scaffold-core/src/migrate.rs`, `classify`), and the contract names no tool. Detection needs:

- **What a Builtin runs.** A list per builtin of the action prefixes and command names its jobs use (`getplumber/plumber`,
  `zizmorcore/zizmor-action`, `aislop`, `ctxharness`, `betterleaks`, `kingfisher`, `ossf/scorecard-action`,
  `docker://pragent/pr-agent`). The package already holds each of these in `Pins.pkl` and `Tools.pkl`. The contract has a
  precedent for a list of builtins (`security_builtins`) and for an optional field that older runners refuse
  (`presets`).
- **What the per-repo file runs.** Its `uses:` lines and `run:` text, followed one step through `mise run <task>` into
  `mise.toml` (or `.mise/`) and through `npm run` or `bun run` into `package.json`. The personalities file is only found
  this way. A scan of the workflow text alone would have reported nothing.

It cannot be certain: a workflow that runs one tool among several (a `gate` job that runs `mise run check`) overlaps
partly. The finding is therefore a warning that names the Builtin and the shared tool and offers both outcomes, never an
edit: keep the Builtin and move what is special into a Preset, or keep the file and ignore the finding with an option.

### What does a grouping cost?

| Cost | Size |
|---|---|
| Renamed Builtins | none: job ids, job names and `without` names stay, so required status checks keep their names |
| Contract change | none for the layout (it is inside the package). The tool list of ADR-0049 is a new optional contract field and raises `requiresRunner` for the release that carries it |
| Moved files for a consumer | eight files become two on the first `upgrade` after the default flips; `upgrade` deletes the ones it rendered, and a hand-edited one is kept, which then runs its tool twice |
| Presets that break | a Preset that amends `zizmor`, `agnix`, `aislop`, `plumber`, `rust-ci`, `inline-scripts`, `scaffold-check` or `agent-docs` as a workflow key fails when the key moves. None of the four consumers has such a Preset (the personalities Presets are `cache-dirs`, `gitignore`, `plumber` as a file, and `renovate`), but a consumer outside this list could |
| Behaviour change | in the merged `analysis`, a push to main is never cancelled by a newer run (documented in `docs/workflow-layer.md`); separate files cancel it |
| Baseline | the 61-configuration frozen baseline moves for every configuration that has these builtins |

Migration, warning and enforcement, as `.agents/rules/consumer-impact.md` requires, are listed in
[#579](https://github.com/pantheon-org/pantheon-scaffold/issues/579) and
[#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577). The precedent for a default change is
pull request [#538](https://github.com/pantheon-org/pantheon-scaffold/pull/538) for issue #412, which pins existing consumers to the old value on
`upgrade`. The owner chose the other way for the layout, on 18-12-2026: existing consumers move automatically, and the
old layout stays available as `separate`.

## What was not checked

- Whether every consumer's required status checks use job names alone. The recipes keep each job id and name, and
  `docs/workflow-layer.md` says so, but no consumer's ruleset was read here.
- The behaviour of a `mise run` or `package.json` indirection deeper than one step.
- `pantheon-agentic-harness-dev-kit`, which was not read, and `all-lights-green`, where only the workflow file names were
  listed. `git-mirror` and `all-lights-green` have no `scaffold.pkl` that this read found.

## Done condition

The written recommendation is above. The ADR proposals are [ADR-0048](adr/0048-render-the-analysis-and-testing-recipes-by-default.md)
and [ADR-0049](adr/0049-detect-per-repo-files-that-duplicate-a-builtin.md); the work they describe is filed as
[#579](https://github.com/pantheon-org/pantheon-scaffold/issues/579), [#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577)
and [#576](https://github.com/pantheon-org/pantheon-scaffold/issues/576).
