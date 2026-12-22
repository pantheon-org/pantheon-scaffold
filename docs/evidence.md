# Archived evidence

Until 22-12-2026 this repository kept the evidence for its published releases, its feasibility spikes and its dropped governance work in an `archive/` folder. [ADR-0063](adr/0063-retire-archive-and-cite-its-evidence-from-docs-evidence.md) retired the folder. Nothing in it was part of the product or run by CI, and git keeps every file.

This page is where the living docs point for that evidence. Each row links the file as it was last kept, on the last `main` commit that still had `archive/`, and, where one exists, the file it was moved from at the tag `pre-refocus` (`6cc7031`, the state before the refocus of 10-11-2026). The move into `archive/` was one commit, [`f19b133`](https://github.com/pantheon-org/pantheon-scaffold/commit/f19b133) (#64), so `git log --follow` on a kept path shows its earlier history.

To run an archived script, check out the tag rather than the kept commit: the move broke the scripts' relative paths and imports.

```bash
git worktree add ../pantheon-scaffold-pre-refocus pre-refocus
```

## The archive's own index

| Kept file | Before the move, at `pre-refocus` |
|---|---|
| [`archive/README.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/README.md) | none: written in the move |

## Release proof

The proof report of 0.1.3, the security dossier and sample check of 0.1.5, the real-repository render reports, and the scripts and test that produced them.

| Kept file or folder | Before the move, at `pre-refocus` |
|---|---|
| [`archive/proof/docs/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs) | [`docs/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/docs) |
| [`archive/proof/docs/proof-report-0.1.3.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs/proof-report-0.1.3.md) | [`docs/proof-report-0.1.3.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/docs/proof-report-0.1.3.md) |
| [`archive/proof/docs/security-dossier-0.1.5.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs/security-dossier-0.1.5.md) | [`docs/security-dossier-0.1.5.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/docs/security-dossier-0.1.5.md) |
| [`archive/proof/docs/sample-check-0.1.5.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs/sample-check-0.1.5.md) | [`docs/sample-check-0.1.5.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/docs/sample-check-0.1.5.md) |
| [`archive/proof/docs/real-repo-workflows.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs/real-repo-workflows.md) | [`docs/real-repo-workflows.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/docs/real-repo-workflows.md) |
| [`archive/proof/docs/real-repo-tooling.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/docs/real-repo-tooling.md) | [`docs/real-repo-tooling.md`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/docs/real-repo-tooling.md) |
| [`archive/proof/scripts/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/scripts) | [`runner/scripts/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/runner/scripts) |
| [`archive/proof/scripts/proof-adoption.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/scripts/proof-adoption.ts) | [`runner/scripts/proof-adoption.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/runner/scripts/proof-adoption.ts) |
| [`archive/proof/scripts/proof-categories.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/scripts/proof-categories.ts) | [`runner/scripts/proof-categories.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/runner/scripts/proof-categories.ts) |
| [`archive/proof/test/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/proof/test) | [`runner/test/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/runner/test) |

## Spikes and phase evidence

The feasibility spikes, the phase evidence folders and the mutation checks, each with its README.

| Kept file or folder | Before the move, at `pre-refocus` |
|---|---|
| [`archive/spikes/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes) | [`tmp/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp) |
| [`archive/spikes/phase-2b-wave-d/mutate.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-2b-wave-d/mutate.ts) | [`tmp/phase-2b-wave-d/mutate.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/tmp/phase-2b-wave-d/mutate.ts) |
| [`archive/spikes/phase-3-hk-spike/spike.sh`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-3-hk-spike/spike.sh) | [`tmp/phase-3-hk-spike/spike.sh`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/tmp/phase-3-hk-spike/spike.sh) |
| [`archive/spikes/phase-4-wave-c/mutate.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-4-wave-c/mutate.ts) | [`tmp/phase-4-wave-c/mutate.ts`](https://github.com/pantheon-org/pantheon-scaffold/blob/pre-refocus/tmp/phase-4-wave-c/mutate.ts) |
| [`archive/spikes/phase-5-dependabot/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-dependabot) | [`tmp/phase-5-dependabot/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-dependabot) |
| [`archive/spikes/phase-5-wave-a/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-wave-a) | [`tmp/phase-5-wave-a/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-wave-a) |
| [`archive/spikes/phase-5-wave-b/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-wave-b) | [`tmp/phase-5-wave-b/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-wave-b) |
| [`archive/spikes/phase-5-wave-c/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-wave-c) | [`tmp/phase-5-wave-c/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-wave-c) |
| [`archive/spikes/phase-5-wave-d/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-wave-d) | [`tmp/phase-5-wave-d/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-wave-d) |
| [`archive/spikes/phase-5-wave-e/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/spikes/phase-5-wave-e) | [`tmp/phase-5-wave-e/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/tmp/phase-5-wave-e) |

## Governance

The desired rulesets and merge settings for the four Rust repositories, the checker and settings tools, their tests and the owner file. Nothing was ever applied to a real repository.

| Kept folder | Before the move, at `pre-refocus` |
|---|---|
| [`archive/governance/`](https://github.com/pantheon-org/pantheon-scaffold/tree/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/governance) | [`governance/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/governance), [`runner/src/governance/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/runner/src/governance) and governance tests in [`runner/test/`](https://github.com/pantheon-org/pantheon-scaffold/tree/pre-refocus/runner/test) |
