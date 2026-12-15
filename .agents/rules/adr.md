# Architecture decision records

A decision that shapes how this repository is built is recorded as an ADR in [`docs/adr/`](../../docs/adr/README.md), in the same pull request that makes it. The ADR says what was decided, why, what else was weighed and what it costs. It is how the next person, or the next agent, learns why the code is the way it is without reading the pull request.

## When to write one

Write an ADR when a change does any of these, and it was a choice between real options:

- Changes the **contract** between the package and the runner: a field, the `schemaVersion`, how the schema is produced or guarded.
- Changes what a **file class** means (owned, seed, external), when the runner may write, overwrite or delete, or what `render`, `check`, `upgrade`, `detach`, `init` or `migrate` guarantee.
- Adds, replaces or removes a **language, tool or dependency** that other code depends on: the runner's language, the pkl evaluator, a template engine, a build or release tool, a test framework. A routine version bump is not one.
- Changes the **shape of the release or CI pipeline**: which job holds which token or permission, what gates a release or a promotion, what the runner is built for, how a tool is trusted.
- Changes how **agents** are given instructions: where rules, skills and agent definitions live, and what a skill must pass.
- **Reverses or replaces** an earlier ADR, or a decision recorded in a design page under `docs/`.

Do not write one for a bug fix, for a new option or Builtin that follows an existing design, for a refactor with no visible effect, or for a change you would not need to explain to a new contributor.

Put the thing in its own home when that is a better fit:

| It is | It goes in |
|---|---|
| A decision taken, with options weighed | `docs/adr/` |
| A decision considered and **not** taken, with the event that would reopen it | `docs/not-doing.yaml` (the page is generated) |
| What the code does now | `docs/*.md` ([docs.md](docs.md)) |
| A rule that must hold on every change | `.agents/rules/` |
| A CI failure and its fix | the recipe book ([failures.md](failures.md)) |

A long design record (`docs/presets-design.md` is the model) stays where it is as the evidence. The ADR is the short, indexed statement of the decision and links to it. Do not copy the design record into the ADR.

## How to write one

1. Find the next number: `ls docs/adr/ | grep -E '^[0-9]{4}-' | tail -1`. Numbers are four digits, never reused and never renumbered.
2. Copy [`docs/adr/template.md`](../../docs/adr/template.md) to `docs/adr/NNNN-short-kebab-title.md`. The title is imperative and says what was decided ("Render Builtin templates with minijinja"), not the topic ("Templates").
3. Fill every section. Keep it short: a page, not a design document. Write only what the owner, the issue, the pull request or the code actually said. Where the sources give no alternatives or no reason, write "None recorded." and do not make one up.
4. Set the status. `Accepted` when the owner has decided; say who and where under Provenance. `Proposed` when you are recommending and the owner has not decided. Never write `Accepted` on the owner's behalf.
5. Add one row to the index in [`docs/adr/README.md`](../../docs/adr/README.md), in number order, with the same title, status and date.
6. Update the pages the decision touches ([docs.md](docs.md)) and link them from the ADR's Evidence.
7. Commit the ADR with the change that carries out the decision ([commits.md](commits.md)), and name it in the pull request's Notes (`Records ADR-NNNN`). A decision that is taken before its code is a `docs` commit of its own.
8. Run `rumdl check docs/adr .agents/rules` and `bash .github/scripts/check-links.sh`, and open the external links you added.

## Changing or retiring one

An accepted ADR is history. Do not rewrite its Decision or Context.

- To reverse or replace a decision, write a **new** ADR that says what it supersedes and why. In the old one change only the Status line to `Superseded by ADR-NNNN`, with ADR-NNNN linking to the new file, and the same in the index. Both changes go in the same commit.
- To fix a wrong fact or a dead link in an old ADR, edit it in place and say so in the pull request. Leave the decision as it was.
- If a decision stops applying without a replacement (the feature is removed), set the Status to `Deprecated` and say why in one sentence under Consequences.

## Inferred ADRs

An ADR written after the fact is marked `Inferred` under Provenance, with the date it was written and the sources it was read from. Its Date is the day the decision landed, not the day it was written. The owner corrects it in place if the sources got the reason wrong.
