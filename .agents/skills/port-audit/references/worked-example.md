# Worked example: tekhne's workflows against pantheon-scaffold

A real run, kept for the judgement calls rather than the output. Both sides: `pantheon-org/tekhne` at `c8416e9`, `pantheon-org/pantheon-scaffold` at `7d41c93`.

## The classification

Seventeen upstream workflows against twenty-one here.

| Bucket | Count | Which |
|---|---|---|
| Present | 10 | `agnix`, `aislop`, `inline-scripts`, `commit-types`, `conventional-commits`, `zizmor`, `plumber`, `pr-auto-rebase`, `release-automerge`, `release-please` |
| We are ahead | 5 of those | `pr-auto-rebase` (App token and `permission-workflows: write`), `release-automerge` (`RELEASE_AUTOMERGE_SCHEDULE` gate), `release-please` (weekly cut, `skip-github-release` on push), `commit-types` (accept/reject table), `plumber` (action v0.7.24 against v0.7.12) |
| Inapplicable | 5 | `codeql` (Rust is unsupported), `python-allowlist` (no tracked `.py`), `skill-audit` and the two `stored-audits` workflows (no `skills/<name>/` tree; `skills = false`), `deploy-docs` (no docs site) |
| Gap | 4 | cache-folder guard, Plumber non-Critical visibility, regression-only skill gate, CodeQL for the other ecosystems |

## The calls worth copying

**"Ahead" is a result, not a non-answer.** The five common workflows differed, and every difference was a local improvement already made after the first port. Reporting them as "already present" would have been true and useless; reporting them as gaps would have proposed a regression. Diff every common file and name the direction.

**Inapplicable needs the local configuration, not intuition.** `deploy-docs` looks like a gap until you notice `docs/` is plain Markdown with no site. `skill-audit` looks like a gap until you notice `options.skills = false` and that `.agents/skills/` is a different layout from `skills/<name>/`. Both facts are one file read away, and both were written into the report with their reason.

**Near-miss, not duplicate.** This repository's issues #189 ("Plumber Builtin: an option to gate on a minimum score") and #186 ("Add a GitHub Pages Builtin") were open. Neither covers what was filed: #189 is about gating on plumber's score, the gap was about *seeing* the findings the gate does not block; #186 is the Pages case, which is exactly `deploy-docs`, so that one was not filed and the mapping was reported. One cross-reference line in #210 does the work: "Not the same as #189: that issue is about gating on the score."

**A record can be an issue.** The CodeQL gap has no consumer — no `pantheon-*` repository uses the TypeScript or Python ecosystem — so it was filed with that sentence in its own body. Filing it is still worth it: it is the only place the package's ecosystem claim and its rendered set disagree.

**Cost is part of the issue.** Each one ended with what would actually block the change: the frozen baseline (a new workflow moves all 61 configurations), the fixture and test, the 15-line `run:` limit that forces a script, and the ruleset context that can only be added after the job has reported once.

## Shape of a filed issue

```markdown
## Gap

The `plumber` Builtin blocks only on a Critical finding and leaves everything
else in the Security tab as SARIF. Nobody reads the Security tab during review,
so a High/Medium/Low finding is recorded and then never seen again.

## Evidence

- `pkl/Builtins/plumber/Builtin.pkl` at 7d41c93, header: "Critical findings BLOCK
  the PR; everything else is visible in Code Scanning and never blocks." The job
  holds `contents: read` and `security-events: write` only, so it could not file
  an issue or comment even if the steps existed.
- `pantheon-org/tekhne` at c8416e9, `.github/workflows/scan-plumber.yml`: `issues:
  write` and `pull-requests: write`; a backlog issue on push to main only; a
  compliance comment on a non-fork pull request; a notice for forks.

## Proposed change

Restore both channels, either always on or behind an option …
```

Note the three habits: the quote is exact, the absence is evidenced by what the job's permissions allow rather than by "it is not there", and the upstream is cited to the line that shows the behaviour.
