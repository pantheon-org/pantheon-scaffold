---
name: port-audit
description: >-
  Audit another repository's CI workflows, git hooks, tooling and agent files against this one, then file the gaps as GitHub issues. Use this whenever the request is "investigate / compare / copy / port X's workflows", "what could we take from X", "does X do anything we are missing", "audit our setup against X", or a bare link to another repository's .github directory. Use it too when the comparison is already done and the only job left is turning findings into issues, even if nobody says "port".
---

# Port audit

Compare an upstream repository with this one, decide honestly what is worth taking, and file what survives as issues that a future reader can act on without redoing the investigation.

This produces a classification of every candidate, reported in chat, and — when the request includes filing — one GitHub issue per gap. The audit alone is a complete answer: "investigate X and see what could be ported" stops at the report. Filing is a separate instruction, because an issue is public and a wrong one is work someone starts; an issue that turns out to be a duplicate is also a request someone has to close.

It does **not** implement the port. The decision record is the deliverable; the implementation is a later pull request with its own tests and baseline refresh. Mixing them makes the issue unreadable and the diff unreviewable.

## When to use

Use this skill when the request is to compare another repository with this one and decide what, if anything, to take: "investigate X's workflows", "what could we port from X", "does X do anything we are missing", "audit our setup against X", or a bare link to another repository's `.github/` directory. Use it again for the follow-up, when the comparison is done and the findings must become issues.

## When not to use

Do not use it to review a pull request, to lint one workflow, or to implement a port. It stops at the report and the issues; the code change is a separate pull request with its own tests. Do not use it when the two repositories share no CI story — the four-bucket classification only pays off when there is an upstream whose decisions are worth reading.

## 1. Pin both sides to a commit

Every claim in the report and the issues names a commit, so a reader a year later can check whether it still holds. Two commits are enough:

```bash
git rev-parse --short HEAD
gh api repos/OWNER/REPO/commits/main --jq '.sha[0:7]'
```

Do this first. A finding without a SHA rots silently: the upstream file changes and the issue keeps asserting something that is no longer true.

## 2. Enumerate both sides, then diff

The web UI is rendered HTML and its file list is a sidebar. Read the bytes instead:

```bash
# What the upstream has
gh api "repos/OWNER/REPO/contents/.github/workflows?ref=main" | jq -r '.[].name'

# One file, raw
curl -sS https://raw.githubusercontent.com/OWNER/REPO/main/.github/workflows/foo.yml

# The same file here
diff -u <(curl -sS https://raw.githubusercontent.com/OWNER/REPO/main/.github/workflows/foo.yml) .github/workflows/foo.yml
```

Then look **outside** `.github/workflows`. A workflow is rarely portable on its own: it depends on scripts, a composite action, a tool pin, a config file, a hook step. Check `hk.pkl`, `mise.toml`, `.github/scripts/`, `.github/actions/`, `scripts/`, and any config the workflow reads. A workflow whose script and pin do not exist here is not a port of one file.

## 3. Classify: four buckets, no candidate skipped

Every candidate goes in exactly one bucket. The value of the audit is that the reader can see the reason, not just the conclusion.

**Present.** Already rendered or written here. Diff the common files before saying this: a name match hides a stale copy, and the newer version is often the local one.

**We are ahead.** A "port" can flow the other way. When the local file has a fix the upstream lacks — an App permission, a schedule gate, a test table — say so explicitly. It stops someone filing an issue that would regress the repository.

**Inapplicable by construction.** Test against this repository's own configuration, not against intuition:

- `options.ecosystem` and the tracked languages: `git ls-files '*.py' '*.ts'`.
- `scaffold.pkl` options: `skills`, `binary`, `releaseShape`, `reviewBot`.
- Whether the thing the workflow builds exists: a docs site, a composite action, a bundled skill.

A check that would always pass vacuously is not a gap. Rust is not a CodeQL-supported language, a repository with no Python gains nothing from a Python allowlist, and `skills = false` means no skill to audit. Write the reason down: "not applicable, because …" is a finding, and leaving it out makes the reader redo the analysis.

**Gap.** Worth porting. Weigh cost against value, and separate a cheap deterministic guard from a product decision. Adding a cache-folder check is an hour; publishing `docs/` as a site is a project, and calling the second a "workflow port" hides that.

Rank the gaps when reporting. The reader wants to know what to do first, not a flat list.

## 4. Check what is already tracked

Search open **and** closed issues, and read the bodies of adjacent ones — not just the titles:

```bash
gh issue list --state open --limit 100 --json number,title,labels
gh issue list --state all --search "keyword1 OR keyword2" --json number,title,state
```

Titles lie by being narrower than the subsystem they name. "Plumber Builtin: an option to gate on a minimum score" is not "Plumber Builtin: show the non-Critical findings", and "code-scanning" does not appear in the title of a Pages issue.

- Same **outcome** as an existing issue: do not file. Comment there if you have something to add, and report the mapping.
- Same **subsystem**, different outcome: file, and cross-reference with the reason: "Not the same as #189: that is about gating on the score, this is about seeing what the gate does not block."
- Covered by an issue in another repository: not covering this one. The issue belongs where the work lands.

## 5. File one issue per gap (only when asked)

One issue per coherent piece of work. A single "port tekhne's workflows" umbrella cannot be closed, reviewed or released.

If the request was the audit alone, stop here: report the gaps with their cost and say they are not filed yet.

**Title:** a noun phrase for the outcome, in the repository's voice.

BAD: `tekhne has ci-no-cache-files.yml`

GOOD: `Add a no-cache-files Builtin that fails when a cache folder is tracked`

The first names the upstream file, so it is stale the moment upstream renames it and it says nothing about the outcome. The second survives, and it is what the changelog should say.

**Labels:** `enhancement`, plus `github-actions` when the change touches workflows or actions.

**Body:** the house shape, exactly:

```markdown
## Gap

What is missing or wrong here, and the consequence. Name the failure, not the missing file.

## Evidence

- OWNER/REPO at abc1234: the path, and the line quoted if a line is the proof.
- This repository at def5678: the path that shows the absence, with a line number where there is one.

## Proposed change

What to build, in enough detail that it can be estimated. Then the cost.
```

The body has to carry its own proof. Every claim gets a path and a commit; the offending line is quoted, not paraphrased, because a quote survives a refactor and a paraphrase does not. Keep the evidence symmetric: what the upstream does, and what is here instead.

**End with the cost.** In this repository that is usually concrete: a new workflow moves every configuration the frozen baseline renders, so the change needs a package fixture, a test and a baseline snapshot refresh in the same commit, as the repository's rendered-files rule requires; scripts belong in the CI scripts directory because of the 15-line `run:` limit, as the ci-scripts rule requires; a new required check needs its context in the ruleset, and only after the job has reported once.

**Say when it is a record, not work.** A real gap with no consumer yet should say so in its own body — "filed as a record; no consumer uses either ecosystem" — so nobody starts it because it is at the top of the list.

## 6. Report the mapping

Close the loop in chat with three groups, because "I filed four issues" hides the judgement:

| Filed | Already covered | Deliberately not filed |
|---|---|---|

For the last two groups, give the reason and the number. The user may disagree with a judgement, and the reasoning is the only thing they can check.

## This repository is a generator

A workflow here is not a file that survives a copy: `Builtins.standardWorkflows(options)` renders it, `check` fails when the rendered file drifts, and the next `render` overwrites a hand edit. So a port lands as:

- a new `pkl/Builtins/<name>/` (workflow + assets + its slice of the file aggregators), or an upgrade to an existing one;
- the registry entry in `Presence.pkl` and the re-export in `Builtins.pkl`;
- dogfooding through this repository's `.scaffold.pkl`, where `Presets` cover what the Builtin does not;
- a fixture under `crates/scaffold-package-tests/fixtures/` and a test.

That ordering matters in the issue: "add a Builtin", not "add a workflow". An issue that says the latter invites a pull request that `check` then rejects.

## Anti-patterns

Each of these has failed in practice. WHY: they look like progress in a diff or a report, and the cost only appears months later.

- **Never copy the YAML.** It is overwritten, and it is invisible to every other `pantheon-*` repository that would have benefited.
- **Filing a vacuous check.** A gate that can never fail is worse than none: it looks like coverage.
- **Treating "we are ahead" as a gap.** Read the local file before filing.
- **Filing an umbrella issue.** Four unrelated ports are four issues.
- **Filing without the cost.** The estimate is half the value of the issue.
- **Filing duplicates because the titles differ.** Read the bodies of the adjacent issues.
- **Implementing.** This skill ends at issues.

## Done means

A reader who trusts nothing can open each issue, check both commits, understand what is missing, and estimate it — without repeating the investigation.

## References

- [Worked example: tekhne's workflows against this repo](references/worked-example.md) — an "ahead" finding, two inapplicable candidates, and a near-miss issue that was not filed, kept for the judgement rather than the output.
