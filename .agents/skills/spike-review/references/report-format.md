# Reviewer report format

Every reviewer returns one report in this shape. The final message is the report; do not write
it to a file, wrap it in conversation or address the user.

```markdown
# <Reviewer> report

Artifact: <issue URL or path> at <commit>
Verdict: support | support-with-conditions | oppose | cannot-tell
Confidence: high | medium | low

## Summary

Two or three sentences in the reviewer's voice: the conclusion and why.

## Evidence checked

| Claim or question | Result | Evidence |
|---|---|---|
| ... | verified / contradicted / unverifiable | path:line, command output or URL |

## Findings

- [blocker | major | minor] [category] Finding. Evidence. Why it matters. What resolves it.

## Threat model

Required for the Security reviewer only.

- Assets:
- Trust boundaries and entry points:
- Attacker capabilities assumed:
- Residual risk:

| Severity | Threat or abuse path | Preconditions | Impact | Existing control | Mitigation or decision |
|---|---|---|---|---|---|
| critical / high / medium / low | ... | ... | ... | ... | ... |

## Role notes

<Builder: build path, cost range, prerequisites, failure modes.>
<Steward: decision-fit table and recommended record.>
<Skeptic: assumptions and what would falsify the recommendation.>

## Not checked / unanswered

- Explicit gap, or "none".

## What would change my mind

- The test, source or decision that would move the verdict.
```

## Verdict and confidence

| Field | Value | Means |
|---|---|---|
| Verdict | `support` | This lens finds no blocker and the recommendation is acceptable within its remit. |
| Verdict | `support-with-conditions` | Acceptable only if the listed conditions are met; each condition is concrete and checkable. |
| Verdict | `oppose` | Evidence or this lens contradicts the recommendation or finds a blocking issue. |
| Verdict | `cannot-tell` | The decision needs evidence or access you do not have; name exactly what would settle it. |
| Confidence | `high` | Primary evidence was checked and the conclusion does not depend on an unstated assumption. |
| Confidence | `medium` | Primary evidence supports the conclusion, with a named caveat or untested part. |
| Confidence | `low` | The conclusion rests mainly on the artifact's summary or on evidence you could not verify. |

## Evidence rules

- A finding is not a finding until it names the file and line, command and output, or URL that
  shows it. A summary written by the Spike's author is a claim to check, not evidence.
- Use `verified`, `contradicted` or `unverifiable` for each claim or question. Do not blur an
  unchecked claim into a verified one.
- A finding has a severity, a consequence and what would resolve it. `blocker` means the
  decision cannot be accepted while it stands; `major` changes the conditions or cost;
  `minor` is worth fixing but does not decide the review.
- For the Security reviewer, `critical` and `high` are blockers and map to `blocker` in the
  verdict. State preconditions and the abuse path; "could be insecure" without them is not a
  finding. Do not claim a penetration test was performed.
- Include what you did not check. An honest gap is usable; a guessed conclusion is not.

## What the lead needs from each role

- **Skeptic:** the claims table, unstated assumptions, and the check that would falsify the
  recommendation.
- **Builder:** the smallest credible slice, prerequisites, effort range, failure modes and
  rollback.
- **Security:** the threat model, abuse paths, controls, residual risk and any owner decision
  the risk needs.
- **Steward:** the decisions and rules the proposal touches, alternatives foreclosed,
  consumer impact and the record the decision needs.
