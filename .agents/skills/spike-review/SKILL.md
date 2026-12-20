---
name: spike-review
description: >-
  Review a completed Spike — a Spike issue, report or evidence bundle — with four independent
  reviewers (Skeptic, Builder, Security and Steward) and return one evidence-backed
  decision: accept, accept with conditions, return for evidence, reject or decision needed.
  Use when asked to review, assess, gate or conclude a Spike, test whether its evidence
  supports its recommendation, or decide whether it is ready for an ADR or implementation.
  Not for performing the Spike, filing or validating an issue, reviewing a pull request, its
  findings or claimed fixes (use pr-findings-review, or pr-review-loop to drive the PR to
  green), fact-checking an ordinary documentation page or command (use pr-findings-review),
  or making the architectural decision yourself.
---

# Spike review

A Spike review tests whether a concluded Spike has earned its recommendation. Four
independent reviewers examine the same pinned artifact through different lenses, report back
separately, and the lead verifies what matters before returning one decision.

The review is read-only. It does not do the Spike, write an ADR, close an issue or start the
implementation. It answers one question: is this evidence enough to decide, and if not, what
is missing?

## When to use

Use it when the request is to review, assess, gate or conclude a Spike:

- "Review this Spike before I accept the recommendation."
- "Is #123 ready to become an ADR?"
- "Check the evidence behind this spike report."
- "Should we build this, send it back for evidence, or reject it?"

## When not to use

- **Doing the Spike.** This skill reviews evidence someone produced; it does not run the
  open-ended investigation.
- **Filing or validating the issue.** Use `issue` to write it and `work-issue` to validate
  its scope before work starts.
- **Reviewing a pull request or its claims.** Use `pr-findings-review` for findings and claimed
  fixes; use `pr-review-loop` to drive an open pull request's checks, comments and fixes to
  green. A pull request that implements a Spike's recommendation is not a Spike gate.
- **Fact-checking ordinary documentation.** A docs page, README or `AGENTS.md` whose command,
  path, count or behaviour needs checking is `pr-findings-review`, not a Spike review.
- **Deciding for the owner.** A trade-off the evidence cannot settle is `decision needed`,
  not a reviewer's preference.
- **No subagent capability and no way to keep four lenses separate.** Run the reviewers as
  four separate passes without sharing drafts, or say the review is limited; never collapse
  them into one opinion.

## The four reviewers

Four reviewers, one owner per lens. All receive the same brief and have no access to each
other's reports.

| Agent | Personality | Lens | Signature question |
|---|---|---|---|
| `spike-skeptic` | Blunt, terse, evidence-first, professionally paranoid | Claims, experiments, baselines, assumptions, missing evidence | "Show me the evidence, not the summary." |
| `spike-builder` | Plain-spoken, practical, allergic to theory | Feasibility, smallest slice, cost, migration, rollback, operability | "What do we build on Monday, and what breaks?" |
| `spike-security` | Quiet, adversarial, precise, no FUD | Threat model, trust boundaries, permissions, secrets, supply chain, data exposure | "Who can abuse this, with what access, and what does it expose?" |
| `spike-steward` | Calm, long-memory, reads against prior decisions | ADRs and rules, alternatives, consumer impact, reversibility, maintenance | "What does this commit us to, and who else inherits it?" |

The full profiles are in [reviewers](references/reviewers.md). A reviewer's personality shapes
its questions and prose, never its standard of evidence. All four flag security concerns;
`spike-security` alone owns the threat model.

## 1. Pin the artifact before spawning anyone

Record the artifact and the commit it is judged at. Extract four facts: the decision it should
unlock, its questions, its recommendation, and its scope and timebox.

```bash
git rev-parse --short HEAD
gh issue view 123 --json number,title,body,comments,state,url
```

For a local report, read the whole file at the pinned commit. If the artifact has no clear
question or recommendation, stop before spawning reviewers and report what is missing. Four
reviewers guessing at different decisions is not evidence.

## 2. Write one shared brief

Fill in [the review brief](references/review-brief.md): artifact, pinned ref, questions,
recommendation, constraints, read-only rules, timebox and report contract. Do not include your
own verdict or any reviewer's output. The brief is identical for all four.

## 3. Spawn four independent reviewers in parallel

Use the four named subagents when they are available. When they are not, spawn four general
subagents in parallel and give each its profile from [reviewers](references/reviewers.md),
[report format](references/report-format.md) and the shared brief. Never give reviewer A's
report to reviewer B before all four have returned.

If the harness cannot run them in parallel, make four separate passes and do not let an
earlier pass's conclusions into a later brief. State the limitation in the report.

## 4. Validate the reports before judging

Check four things, in order:

1. **Complete.** Each report has its verdict, confidence, evidence checked, findings,
   unanswered questions and what would change its mind. Ask once for missing fields; mark a
   report incomplete rather than filling its gaps yourself.
2. **Primary evidence.** A reviewer cites a `path:line`, command output or URL for each
   finding. A security finding also states preconditions, abuse path and impact.
3. **Blocking claims checked by the lead.** Re-run the deciding command or read the cited code
   for every blocker, every critical or high security finding and every disagreement. A
   reviewer is not correct because it sounds certain.
4. **No side effects.** A review changes nothing. Check the tree stayed clean; if a reviewer
   wrote a file, revert only the reviewer's change and report it, keeping any pre-existing
   work.

## 5. Synthesise, then give one verdict

Answer the Spike's questions one by one, then combine the reports by evidence, not by vote.

| Verdict | When |
|---|---|
| `accept` | Every question is answered, no blocker remains, the evidence supports the recommendation, and no owner-only trade-off is open. |
| `accept with conditions` | Supported once the named conditions are met; the conditions are concrete and checkable. |
| `return for evidence` | A question is unanswered or a blocker remains; name the exact experiment, source or decision that would settle it. |
| `reject` | Evidence contradicts the recommendation or the premise is invalid. |
| `decision needed` | Evidence is adequate, but the choice belongs to the owner; state the options and what each depends on. |

Rules that override a tally:

- An evidence-backed blocker stands until it is answered or the owner explicitly accepts the
  risk. One blocker is not outvoted by three `support` verdicts.
- A critical or high security finding is a blocker by default. Do not accept it because
  another reviewer saw no security concern.
- Two reviewers agreeing does not prove a claim; one reviewer opposing does not refute it.
  Run the deciding check; if it cannot run, mark the claim unverifiable and say what would
  settle it.
- Conflicts go in the report with both sides and the evidence that decides them, or with the
  owner question if no check can.

Report in this shape:

```markdown
## Spike review: <title>

Artifact: <issue URL or path> at <commit>
Verdict: <accept | accept with conditions | return for evidence | reject | decision needed>

| Reviewer | Verdict | Confidence | Key finding |
|---|---|---|---|
| Skeptic | support | high | ... |
| Builder | support-with-conditions | medium | ... |
| Security | oppose | high | ... |
| Steward | support | medium | ... |

### Questions

| Question | Answer | Evidence |
|---|---|---|

### Findings and conditions

### Disagreements

### Next action
```

The report includes the lead's evidence table, not four pasted essays. Keep the full reviewer
reports in the session transcript or link them if the user asked to post them.

The Next action names the Spike's deliverable: an ADR, the new `Bug`, `Feature` or `Task`
issues the decision calls for, both, or a not-doing entry. The review writes none of them;
`work-issue` closes the Spike once they exist and are linked.

## 6. Stop without side effects

A review closes no issue, posts no comment, opens no pull request, writes no ADR and changes
no file unless the user explicitly asks for that action after the review. If asked to post the
review, post only the synthesised report as an issue comment and leave the Spike open unless
the user also asked to close it.

## Anti-patterns

Each of these produces a confident report that is not evidence. WHY: the failure looks like
diligence, and the cost lands on the person acting on the verdict.

- **Majority vote.** WHY: three opinions are not a fourth experiment. BAD: "Three of four
  support, so accept." GOOD: "Security found an unauthenticated write path; that blocker
  stands until fixed or explicitly accepted."
- **Anchoring or serial review.** WHY: a draft verdict or an earlier report turns independent
  lenses into agreement. BAD: pass the Skeptic's report to the Builder "for context". GOOD:
  send all four the same brief and read all four only after they return.
- **No security owner.** WHY: "we considered security" is not a threat model. BAD: "Security
  looks fine; it uses HTTPS." GOOD: "The Security reviewer names the assets, trust boundaries,
  abuse paths and residual risk."
- **Personality over evidence.** WHY: being contrary, practical or architectural is not a
  finding. BAD: "The Builder is uncomfortable with the estimate." GOOD: "The estimate omits
  the consumer migration; the rendered workflow changes in six repositories."
- **Subagent side effects.** WHY: four reviewers editing files or commenting make the review
  unreviewable. BAD: the reviewer fixes the workflow it was sent to assess. GOOD: it reports
  the path and line and changes nothing.
- **Review becomes a second Spike.** WHY: unbounded investigation never returns a verdict.
  BAD: "Three more experiments are needed" without naming them. GOOD: "One question is open;
  this measurement on this fixture settles it."
- **Auto-closing the Spike.** WHY: a review recommends; the owner decides and records the
  decision separately. BAD: "Review complete, closing #123 and writing the ADR." GOOD:
  "Verdict: accept; next action is an ADR, which the user asked us to draft separately."

## Done means

The lead returns one verdict, answers each Spike question with evidence, names the conditions
or missing evidence, shows any disagreement and gives the next action. No file, issue, comment
or decision record changed unless the user asked for it.

## References

- [Reviewers](references/reviewers.md): the four personalities, their lens and mandatory checks.
- [Review brief](references/review-brief.md): the shared brief every reviewer receives.
- [Report format](references/report-format.md): the exact reviewer report contract.
- The `pr-findings-review` skill — findings, claimed fixes and documentation claims on a pull request.
- The `pr-review-loop` skill — driving an open pull request's checks and comments to green.
