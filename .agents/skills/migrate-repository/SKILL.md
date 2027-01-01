---
name: migrate-repository
description: Walk an agent through bringing an existing repository under pantheon-scaffold with `pantheon-scaffold migrate`. Use when asked to onboard, adopt or migrate a repository, when a `migrate` dry run reports drifted files, or when someone must choose between keeping a file as a Preset and replacing it with the scaffold's file. It reads each drifted file's difference, sorts it as cosmetic, a pin or timeout, or a change of behaviour, recommends keep or overwrite per file, asks the owner about behaviour changes only, then writes, proposes an issue for each kept addition other repositories would want, checks and opens one pull request. Not for upgrading a repository that already has a scaffold config, and not for adding a Builtin.
---

# Migrate a repository under pantheon-scaffold

## Mindset

A drifted file is not a defect. It is a file the repository wrote before the scaffold existed, and somebody had a reason for every line. The runner can say *what* differs; only you can say whether the difference matters. Do that sorting, put the answer in front of the owner in one table, and ask only about the files where a behaviour would change.

## Prerequisites

- The repository root is your working directory, with `.git` in it and a clean tree.
- `pantheon-scaffold`, `mise` and `gh` are on the `PATH`, and `gh` is signed in. `migrate` pins a verified release through `gh`.
- The repository has no scaffold config yet (`.scaffold/config.pkl`, `.scaffold.pkl` or an older `scaffold.pkl`). With one, use `pantheon-scaffold upgrade` instead.

## When to Use

- Someone asks to onboard, adopt or migrate a repository onto the scaffold.
- A `migrate` dry run lists `drifted` files and nobody has chosen what happens to them.
- The owner asks "how different are these really?" about a drifted file.

## When Not to Use

- The repository already renders from a scaffold config: that is `upgrade` or `render`.
- You need to change what a Builtin renders: that is a change to the scaffold itself, not a migration.
- The owner wants every file replaced without review: run `migrate --accept-builtins --write` and skip the sorting.

## Principles

1. **Dry run first, and read it all.** `migrate` writes nothing without `--write`, so the report costs nothing and shows every file before anything moves.
2. **Compare values, not text.** The runner already compares YAML by value. A line it reports is a real difference; a list it only counts (`steps: 6 vs 8`) is a difference it cannot explain, so you open both files.
3. **Sort every difference into one of three kinds.** The kind decides who chooses ([classify-drift.md](references/classify-drift.md)).
4. **Keep what protects the repository, replace what only differs.** A kept file stops following the scaffold; an overwritten file loses the repository's own lines. Pick the smaller loss.
5. **Ask once, with a table.** One question per file that changes behaviour, none for the rest.

## Procedure

### 1. Run the dry run

```bash
pantheon-scaffold migrate --toolchain <version>   # a Rust repository; leave --toolchain off for TypeScript
```

Ask the owner whether the repository reports its adoption (`pantheon-scaffold telemetry` says what is sent) and add `--telemetry` or `--no-telemetry` to the write; an agent's shell has no terminal, so `migrate` cannot ask. Pass `--ecosystem`, `--composite-action`, `--git-dependency-ignore` and `--features` the way the repository already works, or files will show as drifted for that reason alone. Save the report.

Read the `tool` lines at the top: they name the linters and formatters the repository already runs (markdownlint, Biome, Prettier, ESLint, typos, taplo, cargo-machete, cargo-nextest, cargo-llvm-cov). Where the scaffold has a Builtin for one (markdownlint, Biome), `migrate` writes the option (`markdownlint = true`, `biome = true`) into the generated `.scaffold/config.pkl`, so the scaffold runs the tool the repository has and leaves `rumdl` out; never add the scaffold's second tool beside it. The others are only reported; one found in a workflow names that workflow, so keep the step when `migrate` replaces the file. Read the `skill` lines too: a `skills/<name>/SKILL.md` makes `migrate` write `skills = true` and `skillName`, so the scaffold audits it, and the first audit can fail below B; tell the owner. With several skills `migrate` stops and asks for `--skills --skill-name <name>`; ask the owner which one. A skill under `.agents/skills/` is a development skill and is only reported (docs/migrate.md, "Skills the repository ships"). File an issue for any tool you meet that the matrix does not list (docs/migrate.md, "Tools the repository already uses").

Read any `warning` line under the report. `hk.pkl is the repository's own and does not import hk.shared.pkl` means the scaffold's hook steps would never run: ask the owner whether to adopt them (the one-off steps in docs/adopting.md, "One-off: hk.pkl", which keep the repository's own steps) or to leave the hk Builtin out with `without { "hk" }`.

Read each `duplicate` line: a workflow of the repository's own runs a tool a rendered Builtin also runs. Open the file and say what it does beyond the Builtin (a combined report, an extra step). Recommend keeping the Builtin and moving that extra into a Preset; if the owner keeps the file, add `--ignore-duplicate <path>` to the write (docs/migrate.md, "A workflow that duplicates a Builtin").

Read the list under `localFiles is on`: the repository's own workflows, scripts and actions, each of which needs a reason or a Builtin that replaces it. Then read `Builtins this repository does not use` beside it and beside what the repository does by hand (tests or lint for its scripts, a scan, a hook). For step 4, name the Builtins that would close a gap, each with the option and what it would add; do not paste the whole list (docs/adopting.md, "Local files").

Read the two `release` lines: they say which version `.release-please-manifest.json` starts at and which `release-type` `release-please-config.json` gets, and why. Run `git fetch --tags` first if the clone may lack tags. Check them against the repository's latest GitHub release and the file it bumps today (`package.json`, `Cargo.toml`). A repository with releases must not start at `0.0.0`. A `simple` type where the old workflow bumped a version file means nothing set `release-type`. Read the release `warning` lines under the report: one names a `Cargo.toml` or `package.json` version that `simple` would not bump, a tag-triggered workflow that would create the release again, or a changelog-fragment folder, each with its fix. Tell the owner, and apply each fix to the seeded `release-please-config.json` or the workflow after the write; `migrate` prints them once and nothing checks again (docs/migrate.md, "The release history").

A `warning` line with `commit subjects start with a conventional commit type` means the repository does not write conventional commits, so the title check would fail its pull requests and release-please would propose no release. Ask the owner which fix they want: conventional pull request titles from the onboarding pull request on, or the Builtins left out with the `without` line it gives (docs/migrate.md, "The commit subjects").

Verify: the last line reads `migrate: N identical, N drifted, N new, N per-repo. Nothing was written.` and `git status` is still clean.

### 2. Read each drifted file against its counterpart

For every `drifted` line, read the explanation under it, then open the repository's file and the scaffold's render side by side. `pantheon-scaffold render` into a scratch copy gives the render; the Builtin's file is the second column of the explanation.

Verify: you can say, for each file, what the repository's version does that the scaffold's does not, and the reverse.

### 3. Sort and recommend

Put each file in the table below, using [classify-drift.md](references/classify-drift.md) for the kinds and for the files that always need care (`.gitignore`, release and security workflows).

| File | Kind | Recommendation | Why |
|---|---|---|---|
| `.github/workflows/scan-plumber.yml` | pin or timeout | overwrite | only action pins and a timeout differ |
| `.gitignore` | behaviour | keep | the scaffold's list would stop ignoring `.env` |

Verify: every row names one of `keep` or `overwrite`, and every `behaviour` row says what would change for the repository.

### 4. Ask about behaviour changes only

Show the table, and under it the Builtins worth switching on and the repository's own files with the reason you propose for each. The owner decides which Builtins to add and confirms the reasons. Ask the owner a question for each `behaviour` row, naming what changes if they overwrite. Do not ask about cosmetic or pin rows; state your recommendation and proceed unless they object.

Verify: each `behaviour` row has an answer from the owner, in their words.

### 5. Write on a branch

```bash
git switch -c chore/adopt-the-scaffold
pantheon-scaffold migrate --toolchain <version> --keep <path> --overwrite <path> --write
```

Name every drifted file with `--keep` or `--overwrite`, or give `--as-presets` or `--accept-builtins` for the rest. `--overwrite` needs the files it replaces committed, which is why the tree starts clean.

Read the `orphaned` lines of the dry run first: each names a script or action that a replaced file used and nothing left after the write uses. Check each against the scaffold's replacement (it usually runs a script of its own under `.github/scripts/`), list them for the owner, and add `--remove-orphans` to the write only on the owner's yes (docs/migrate.md, "Files a replaced file leaves behind"). Then lock the tools:

```bash
mise lock
```

When the repository had no `mise.lock` before, write it with the mise version the rendered workflows name under `mise-action`, for example `mise x aqua:jdx/mise@2026.10.25 -- mise lock`. A newer mise can start the file in a format the workflows cannot read: CI then fails with `is not in the lockfile`, and nothing fails locally.

Verify: the command exits 0 and prints the Presets proof for each kept file; `git status` lists `.scaffold/config.pkl`, the new files and `.scaffold/presets/`.

### 6. Findings to feed back

Under each `preset` line, `migrate` lists what the kept file `adds beyond the scaffold's file:`. Each line is a candidate, not a finding: a setting only this repository needs stays in its Preset, and one other repositories would want belongs in the scaffold. A line marked `(inert: enabled is false)` changes nothing today. For each kept file with an addition worth sharing, search `pantheon-org/pantheon-scaffold` for an open or closed issue that already covers it, then propose one issue per file to the owner, grouping its additions, and file those the owner approves:

```bash
gh issue list --repo pantheon-org/pantheon-scaffold --state all --search "<Builtin> in:title"
gh issue create --repo pantheon-org/pantheon-scaffold --type Task --title "feat(<Builtin>): <what to carry>" --body-file issue.md
```

The body needs the sections the scaffold's backlog check reads: `## Gap`, `## Evidence` (the `adds` lines and a link to the Preset), `## Proposed change`, `## Consumer impact`, `## Acceptance criteria` and `## Conditions of satisfaction`. Name the issues, and the proposals the owner turned down, in the pull request of step 7.

Verify: every `adds` block is either covered by an issue (new or existing) or named in the pull request as not filed.

### 7. Check, then open one pull request

In `.scaffold/config.pkl`, set the options of the Builtins the owner chose and give each own file its reason in `localFiles`. A file another repository would want gets the link of the issue that proposes it. Then:

```bash
pantheon-scaffold render && git add --all
pantheon-scaffold check
```

Expected result: exit 0. Exit 4 with `localFiles gives no reason for it` names a file still without one; never write a reason the owner has not seen. Open one pull request from the branch. Its description lists each drifted file with the choice and the reason, so the reviewer reads the decisions, not the diff.

Verify: the repository's own CI is green and every review comment is answered before you call the migration done.

## Quick Commands

```bash
pantheon-scaffold migrate --toolchain 1.96.1                 # dry run
pantheon-scaffold migrate --toolchain 1.96.1 --keep .gitignore --accept-builtins --write
pantheon-scaffold check                         # Expected result: exit 0
```

## Anti-Patterns

### NEVER run `--write` with `--accept-builtins` to make the refusal go away

WHY: the refusal is the runner telling you a file has no choice yet. `--accept-builtins` replaces every drifted file, including the ones that carry the repository's own protections.

BAD: `migrate --accept-builtins --write` because `--write` said `N drifted file(s) have no choice`.

GOOD: sort the files, then `--overwrite` the cosmetic and pin files and `--keep` the rest.

Consequence: a `.gitignore` or a release workflow is silently replaced, and the loss shows up weeks later as a committed secret or a release that publishes on its own.

### NEVER ask the owner about every drifted file

WHY: a question per file hands the sorting back to the person who asked you to do it, and the real decisions drown among the cosmetic ones.

BAD: "Five files drifted. Keep or overwrite each?"

GOOD: "Three differ only in pins and a timeout, and I will overwrite them. Two change behaviour: `.gitignore` would stop ignoring `.env`, and the release workflow would stop merging its own release pull request. Keep or overwrite those two?"

Consequence: the owner picks at random to get through the list.

### NEVER trust a counted list as "the same"

WHY: the explanation counts lists (`steps` 6 vs 8) instead of printing them, because a step list has no short sentence. A count that differs hides what the extra steps do.

BAD: reading `steps: 6 vs 8` as a pin difference.

GOOD: open both files and read the extra steps, as in [classify-drift.md](references/classify-drift.md).

Consequence: a step that merges a release or posts a comment is dropped without anybody having read it.

### NEVER edit a kept file as part of the migration

WHY: a kept file is reproduced byte for byte by its Preset, and the runner proves it. An edit during the migration breaks that proof and mixes two reviews in one pull request.

BAD: tidying a kept workflow while moving it into `.scaffold/presets/`.

GOOD: migrate it unchanged, then open a separate pull request for the tidy-up.

Consequence: the reviewer cannot tell a decision from a rewrite.
